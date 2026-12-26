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
