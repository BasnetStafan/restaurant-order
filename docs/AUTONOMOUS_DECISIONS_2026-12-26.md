# Decisions taken on the owner's behalf, 2026-12-26 (overnight)

The owner said on the night of 2026-12-25/26: "go for next. Work autonomously. I will review in the morning after you finish all the phases", and then: "Approve the one you recommend while I am asleep. Make a list of these autonomous decisions so that I could review tomorrow."

Each row is the recommended option, taken as approved for overnight work. Each one can be reversed. **Nothing is committed or pushed**: CLAUDE.md requires the owner's explicit approval for a commit and an explicit instruction for a push, so both wait for the morning review.

How to review a phase on its own: the trees in `~/backups/restaurant-order/phase-trees.txt` are snapshots of the working tree (no commits). `git diff <tree-before> <tree-after>` shows one phase's changes.

## Release-audit decisions (audit §7)

| # | Decision | Taken | Why | Where it shows | To reverse |
|---|---|---|---|---|---|
| D1 | Deployment target (audit §7.1, B5) | **VPS**, printers over CloudPRNT. Shop-LAN direct printing stays supported for a LAN install | The owner's product answer of 2026-12-25 was "Runs in vps", and HARDWARE.md says VPS | Phase 2 bundle and service files work on either; OPERATIONS.md and spec §2.5/§16 describe the VPS shape | Rewrite the spec section and OPERATIONS.md for LAN; no code depends on it |
| D2 | Multi-shop model (§7.2, B8) | **One installation per shop** for now | The smallest change; data already isolates branches inside one shop | Phase 4 moves the shop name, homepage copy and logo into shop-profile data | A multi-tenant model would be a separate, large change |
| D3 | Product name (§7.3, B8) | **TIMuRu is the product**; the shop name is data (shop profile), today "Timmur" for the showcase shop | CLAUDE.md, the spec, PRODUCT.md and DESIGN.md all say TIMuRu; "Timmur" reads as the restaurant's own name | Phase 4: templates show the shop-profile name; product-level copy says TIMuRu | Change the shop-profile name, or the catalogue's product string |
| D4 | Square (§7.4, B1) | **Release with Square off.** The production gate (phase 1) refuses `SQUARE_*` unless `SQUARE_PAYMENTS_APPROVED=1`. Phase 5 fixes the code paths against the stub, but Square stays off until a sandbox proof and the owner's answers to SQ-1..3 | Money safety; no sandbox credentials tonight | Phase 1 gate; phase 5 change | Set `SQUARE_PAYMENTS_APPROVED=1` after the sandbox proof |
| D5 | Audit log access (§7.6, SEC-4) | **`reports` permission, scoped to the working branch**, as the spec says; suite RB-09 is updated to match | The spec is product truth; reproduced leak: a kitchen account exported 5,000 rows across branches | Phase 6 security change | Drop the gate and restore RB-09 |
| D6 | KR-1 stale table link (§7.7) | **Build the design already approved on 2026-12-12** (spec §15.4, "the visit ends at payment") if it fits in phase 6 tonight; otherwise it stays as an open blocker in the morning report | It is an approved design, not a new decision | Phase 6 | — |
| D7 | Legal review (§7.8) | **Not decided.** Needs a professional (privacy notice, 特定商取引法, qualified-invoice fields) | Not an engineering call | Listed as open in the morning report | — |
| D8 | Push and checkpoint split (§7.9) | **Not done.** No push, no tag, no history rewrite | CLAUDE.md: never push unless told | — | Tell me to push |

## Decisions made while building

| # | Phase | Decision | Why |
|---|---|---|---|
| D9 | 2 | Production never migrates at boot; migrations run through `server --provision`, which the deploy script calls only after a proven backup. Dev still migrates at boot | B6 asked for a backup before migrations; this makes it impossible to skip |
| D10 | 2 | Worker thread stack 8 MiB and DB pool 15 become config settings (defaults as stated) | B6 (stack-overflow history); pool size was hard-coded |
| D11 | 2 | `cleanup_fixtures` now deactivates run-stamped fixture staff and branches (it used to leave accounts and branches alone). The owner account (id 1), showcase staff (601–604) and branch 1 are never touched | B7: about 640 active fixture accounts with readable passwords |
| D12 | 2 | Backups default to unchanged behaviour; retention, image archive and off-machine copy are opt-in settings, used by the production timer | Keeps the dev discipline exactly as it was |
| D13 | 2 | The fixture stamp is "a run of six or more digits" in the email or branch name, not only the full `YYYYMMDD-HHMMSS` stamp: some suites stamp the time only (`ra-mgr-193255`, `uw2k-2145045`, "UW5 Proof Annex 231538"). Account 676 ("PW Staff pw5 edited", no stamp) stays active: it may be a hand-made account, so it is left for you | No real account or branch name carries six digits in a row; the checks after the run show 6 active staff (1, 601–604, 676) and 1 branch |
| D14 | 2 | CI (`.github/workflows/ci.yml`) runs `scripts/check.sh` only. The HTTP suites stay local until they can target a throwaway database | The suites assume the dev database and a running app on :3200 |
| D15 | 3 | Phase 3 scope: the admin top-10 (UX-1, UX-5, BUG-3, BUG-2, UX-6, UX-7, UX-8, UX-3, UX-2, UX-4) plus the small items around them: UX-11, UX-12, UX-13, UX-14, safe-area insets, BUG-4, BUG-5, BUG-6, staff contrast. On guest pages: GUX-2..13, 15, 16, GBUG-5, GBUG-6. **Deferred:** UX-9 (compact list rows: it changes how every list is edited), UX-10, UX-15 option state, BUG-7 (EN item names on staff screens: the audit asked you to confirm), GUX-14 (needs a placed order to test) | Fits one night with full browser verification; the deferred items either need your call or reshape flows |
| D16 | 3 | Wording change: a menu card states the tax once, "￥1,050 (tax incl., 10%)" / "(tax incl., 8% reduced)" and 「（税込・10%）」/「（税込・軽減8%）」; the item sheet keeps the full line with the inner-tax amount, its English now "Tax included, 8% reduced rate" (no ASCII hyphen; the Japanese is unchanged). Money rules unchanged (same amounts, same class shown) | The audit's GUX-6; the spec needs the class and "tax included" shown, which both lines still do |
| D17 | 3 | On a phone (≤767 px) the guest cart bar is hidden and the bottom nav's Cart tab becomes the cart control: it turns maroon with the count badge when the cart has lines. The cart total shows on the cart page and in the add toast, not on the menu | The audit's GUX-3: the two controls sat on top of each other and did the same thing; this took fixed chrome from 35–45 % to 26 % |
| D18 | 3 | "Call staff" moves to the dine-in menu's search row, not into the header | The header is shared by dine-in pages that do not carry the call state; the search row gives the same one-tap reach |
| D19 | 3 | The intro text on 11 task and list screens moves behind a closed "About this page" disclosure. Closing and cash keep theirs visible, because those lines carry the business date | UX-8; the business date is working information, not help |
| D20 | 3 | On narrow screens the counter's Delete-slip and Billing buttons move into the open slip sheet; the bar keeps the count/total button, Hold (takeout) and Place order | UX-4: four buttons do not fit one 390 px row; the audit suggested moving Billing into the slip |
| D21 | 3 | Card photos and the guest logo: a 320 px JPEG variant is made at upload and backfilled (dev boot and `--provision`); the logo ships as 96/192 px WebP (6 KB / 17 KB). The 512 px PNG stays for the receipt raster | GUX-2/17: takeout image bytes at 390 fell from 2.11 MB to 0.95 MB |
| D22 | 4 | Staff page titles, the top bar and the login card say "TIMuRu Admin", not the shop name | The audit asked for no shop literal in staff chrome; staff sign in to the product. Alternative: show the shop name in the top bar (one template line) |
| D23 | 4 | Homepage words get their own page (Settings → Shop → "Edit the homepage words and story", `/admin/content/homepage`) instead of more fields on the shop form | The shop form is posted by the cms/branches suites and by owners for contact edits; a separate form cannot blank the homepage copy by accident. Same content permission, same audit action |
| D24 | 4 | The story photo is picked from the branch's own items that have a photo (combobox); no new upload | No new upload path or storage; an unset story photo falls back to the hero photo |
| D25 | 4 | The logo stays bundled (web WebP variants and the receipt raster); a per-shop logo upload is not built | It needs an upload, derivatives and a receipt raster path: logged as an open item |
| D26 | 4 | The showcase copy lives in `scripts/showcase_shop_copy.sql`, run by `cleanup_fixtures.sh` only while branch 1's hero title is empty | One source for the showcase words; an owner's edits are never overwritten |

