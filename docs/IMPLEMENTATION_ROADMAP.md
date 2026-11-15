# Restaurant order — implementation roadmap

Written 2026-11-14 from docs/AGENTIC_COMMERCE_REFERENCE_AUDIT.md
and docs/RESTAURANT_FEATURE_MATRIX.md. Rules that bind
every phase: work directly on sagar; NO git commits
without Basnet's review; the check.sh gate prints ALL
CHECKS PASSED at each phase end; the app is restarted by
the proven procedure and live-proven; staff English,
customer JA default / EN toggle; no functionality is
deleted without Basnet's explicit approval; money rules
change only when a phase below says so, out loud.

## Phases A-E — COMPLETED 2026-11-14 (committed as `eca5d7d`)

Phase A — page-level EC design parity for staff pages.
DONE (this run). Content areas rebuilt to EC composition
using classes already in admin.css; sidebar untouched.
Incidental fix shipped inside this phase's window: the
register_pay_at decode defect (stray fields on PrintJob)
— root cause and the one-file fix are in the covering
report; audit §15(b) records the standing rule it made.

Phase B — CMS in the EC pattern. DONE 2026-11-14.
Migration 20261114000011 (shop_profile, notices,
content_pages) + models/repository/service/views/
controllers written; remaining: content pages templates,
module/route wiring, sidebar Content section, customer
footer chrome (profile + page links), notices band on
both menus (config customer_notice = fallback only),
/info/{slug}, gate + live loop proof. Audit §14 fixes
the deliberate divergences: plain-text bodies (no
markdown/HTML), no revisions table, no date windows on
notices, receipt shop_name stays config.

Phase C — larger customer card photos. DONE 2026-11-14.
Customer CSS only: card photo aspect 2:1 -> 4:3 in the
Theme A block; no new derivative sizes (thumb 480px cap
covers the rendered width); no-image fallback uses the
same box. Verify both menus live.

Phase D — options master registry. DONE 2026-11-14 (migration 00012, /admin/options). Originally queued, re-grounded
by audit §7: EC has NO modifier concept — its variant
combinations are the WRONG template for modifiers, so
Phase D's registry design stands as Basnet specified it
(registry option_groups/option_values +
item_option_attachments; dedupe by group name + identical
value set; cart_line_options remapped through the
old->new value map — one live row today; order snapshots
untouched). The brief's "required/optional + single/
multi semantics as today's groups have" is corrected by
the code: today's groups are single-select, exactly-one,
first value pre-checked — the registry carries exactly
that, and gains no invented semantics. Attach UI uses
EC's data-combobox (searchable selector) pattern.

Phase E — staff registration. DONE 2026-11-14 (/admin/staff). Originally queued, re-grounded by
audit §3/C7: EC's own order was plain admins first
(migration 00001), roles+areas later (00003). Phase E
ships the first step on the restaurant's existing staff
shape (no role columns exist): list/register/edit/
activate with the brief's lockout guards (no
self-deactivation, last-active protection, bootstrap
owner deactivate-only). The EC area-permission matrix
is FUTURE (see R4), not Phase E scope creep.

## Session 6 — hardening + in-store deploy (from the spec)

Still ahead, unchanged: LAN deploy on the shop PC,
real-printer proof (hardware purchase is Basnet's open
call — research in docs/HARDWARE.md), backup of the
shop PC database, staff runbook. Prerequisite per audit
§16: T1 below lands first, so hardening starts from a
suite-covered baseline.

## Future phases — awaiting Basnet's approval, do NOT build

T1. Committed test-suite library (audit §16) — DONE
2026-11-15 (Stage 2 of the final polish programme: 7
suites, 162 checks, baselined 148 pass / 14 known-defect
failures, then driven to 162/0 by the Stage 3 fix loop).
Original text: convert
the per-phase live proofs into persistent suites —
staff CRUD, dine-in round trip, takeout round trip,
billing incl. KOMOJU-stubbed capture, options registry,
CMS. Highest-value next investment: every later phase
regresses silently without it (the register_pay_at
defect reached production-shaped use before any suite
noticed).

R1. Admin depth set (from the bring-in inventory,
re-grounded): orders pagination (the floor list is the
first list that will outgrow return-all), dashboard
stat composition (today's orders/sales, open sessions,
failed print jobs, open staff calls), paged audit view.

R2. Menu CSV import/export in EC's contract
(x-csrf-token header uploads, per-row errors).

R3. Customer-depth candidates: dish ratings without
accounts; AI ordering assistant (Ollama is already the
house pattern from EC's agent chat); emailed receipt
for takeout prepay (imports EC's mail queue discipline,
audit §13).

P1. Promotions/coupons (audit §10): EC's fixed-yen
coupon is the reference model. The math shape is fixed
in advance (discount inside tax-inclusive totals before
the per-class split; KOMOJU charges the discounted
total; the bill freeze snapshots it) — approval still
required because it IS a money-rule change.

D1. Ingredients / recipes / stock movements: new
domain (Ingredient, Recipe, StockMovement per the
architecture doc). EC's stock ledger discipline is the
pattern (append-only movements, placement-transaction
writes); dish availability could then derive from
ingredient stock — but the manual sold-out flag stays
regardless (audit C2), so this is a kitchen-costing
feature, not an availability takeover.

D2. Delivery + pickup configuration: home delivery is
a NEW sales channel (fees, areas, courier handoff) and
a money-rules decision before it is a code decision;
PickupConfiguration (lead times, prepay toggle) can
land earlier and smaller if the shop asks.

D3. Branch support: second server per shop (printers
are LAN-bound); cross-branch anything is reporting/
export. No schema pre-building (audit C4).

R4. Staff roles + area permissions: EC's model
(owner/staff + areas) translated to restaurant areas
(orders/billing, menu, content, tables, staff/profile),
built only when a real shop needs the split (audit C7).
TOTP two-factor for staff (EC has it for admins) rides
with this phase if Basnet wants it.

## Standing proposals (not phases)

Discount codes beyond P1's model, home delivery beyond
D2's decision, dish ratings beyond R3's candidate —
each returns to Basnet as its own proposal with the
audit section that governs it. Nothing here is
pre-approved by being listed.
