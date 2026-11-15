# Restaurant feature matrix

Written 2026-11-14 with docs/AGENTIC_COMMERCE_REFERENCE_AUDIT.md.
One row per feature: what the EC reference has, what the
restaurant has today (verified against the tree and the
live database), and the target. Basnet's mapping:
Products->MenuItems, Variants->Sizes/menu variants,
Options->Modifiers/add-ons, Inventory->Ingredient/stock,
Cart->Order cart, Checkout->Delivery/pickup/dine-in,
Customers->Ordering customers, Admin users->Restaurant
admins/staff, Store settings->Restaurant/branch settings.

States: BUILT = live and proven; PARTIAL = built with a
named gap; ABSENT = not present; FUTURE = roadmap,
approval-gated; OUT = deliberately excluded (fixed point).

| Feature | EC reference | Restaurant today | Target |
|---|---|---|---|
| Catalogue master data | Products + categories, full CRUD, CSV, archive-not-delete | MenuItems + MenuCategories CRUD in EC page grammar (Phase A), deactivate-not-delete | BUILT; CSV import/export is roadmap R2 |
| Item images | Gallery (multi-image) + derivatives | Single image per item + thumb/medium derivatives, EC upload flow | BUILT (single image is the menu's need) |
| Variants (sizes as units) | Axes -> options -> combinations with own stock/price/SKU | ABSENT — sizes are modifier values with +delta | FUTURE (EC combination model) only if absolute-price variants are ever needed |
| Options / modifiers | ABSENT in EC (no add-on concept) | Per-item single-select groups, price deltas, snapshots (Session 2) | BUILT — master registry at /admin/options (migration 00012) with per-item attach; line price floored at ¥0 |
| Searchable selectors | data-combobox in admin | data-combobox live: option attach picker, items category filter, item-edit category, orders table/session filter | Wider wiring follows the admin combobox rule as lists grow |
| Inventory (sellable stock) | Per-variant quantity + append-only ledger, placement decrement | OUT — manual sold-out flag per item | Stands (audit C2) |
| Ingredient stock | No EC counterpart (EC stocks sellables, not inputs) | ABSENT | FUTURE domain: Ingredient + Recipe + StockMovement, approval-gated |
| Order cart | Account cart (persists, merges guest cart at login) + session cart | Shared table cart (dine-in, per table session) + phone-key cart (takeout) | BUILT — the shared table cart has no EC counterpart and is the dine-in centre |
| Checkout — dine-in | EC checkout is shipping-shaped (address, slot, carrier) | Bill request -> freeze -> phone pay (KOMOJU) / register intent / counter | BUILT (Session 5 + Phase 7) |
| Checkout — pickup | (EC has no pickup) | Takeout: name+phone, pay-at-pickup or KOMOJU prepay, daily pickup numbers | BUILT (Session 4/5) |
| Checkout — delivery | EC shipping fees/slots/carriers | ABSENT | FUTURE, money-rules decision first |
| Payments (online) | KOMOJU + Stripe gateway trait, webhooks, refunds | KOMOJU only (adapted Session 5): hosted page, webhook ledger, idempotent capture, split payments per table session | BUILT; Stripe OUT (no restaurant role); KOMOJU refunds are dashboard-manual in EC too |
| Payments (counter) | COD method | Cash (change + drawer kick) / external card terminal, recorded by staff | BUILT |
| Discounts / coupons | Fixed-yen coupons, usage caps, member grants | ABSENT | FUTURE, propose-only (audit §10 fixes the safe math shape) |
| Pricing promotions | Sale price + window; discount % as label | Item highlight badges only （人気/おすすめ) | Stands; sale pricing FUTURE with coupons decision |
| Tax | Classes + dated rates, per-class breakdown rows persisted | Bare 8/10 rate per item, EC tax math, per-class breakdown shown (not persisted as rows) | Stands (audit C6); classes are a data change away if law/rates change |
| Orders (kitchen) | Shipping lifecycle received->shipped->delivered | placed->cooking->served / ready->picked_up, floor board, cancel with reason | BUILT |
| Order printing | Packing slips / label CSV (paper as documents) | ESC/POS kitchen + counter tickets, receipts, supervised worker, reprint/cancel tickets | BUILT — no EC counterpart; restaurant-born, Session 3 |
| Table management | No EC counterpart | Tables create/rename/token (hash stored, URL shown once)/activate-deactivate (NO delete), staff calls | BUILT — restaurant-born |
| Ordering customers | Member accounts (registration, TOTP, addresses, mypage) | OUT — phone sessions; takeout identity = name + phone | Stands (audit C1) |
| Favourites / history / reorder | On the member account | History + reorder on the phone session. **Favourites REMOVED 2026-11-14 at Basnet's direction** - no use case in restaurant ordering | BUILT (adapted); favourites REMOVED |
| Reviews / ratings | Product reviews + rating aggregate | ABSENT | FUTURE candidate R3 (account-free dish feedback) |
| Admin users | admins + role (owner/staff) + area permissions + TOTP option | Staff registration BUILT: /admin/staff register/edit/activate/deactivate with self + last-active guards; single role by design | Roles/permissions R1-R4 FUTURE (roadmap-gated) |
| Admin audit trail | admin_audit_logs + member-side logs | staff_audit_logs append-only, dashboard shows latest 10 | BUILT; paged audit page is R1 |
| Store settings | shop_settings DB row (name/contact/SEO/maintenance/invoice no.) | HYBRID BUILT: customer-visible profile in DB (shop_profile, /admin/settings/profile); infra stays config.toml; the receipt/ticket shop name reads the DB profile first, config as fallback | As documented in the reference audit §14 |
| Restaurant/branch settings | Single-store settings | shop_profile (Phase B: name, phone, address, hours) | BUILT (Phase B); Branch FUTURE (second server, not a row) |
| CMS notices | notices (window + visible flag) on home | BUILT: DB notices with full CRUD at /admin/content/notices (JA/EN, publish flag); the config one-liner survives only as a fallback when no notice is published | — |
| CMS pages | content_pages (markdown/HTML, revisions, system pages) | BUILT: plain-text pages at /info/{slug} with full CRUD at /admin/content/pages (JA/EN, publish flag) | No markdown/HTML by design (audit C6) |
| CMS home composition | home_sections / home_slots | OUT — the menu is the home | Stands |
| Email | Transactional queue VERIFIED; campaigns built but disabled by default | ABSENT entirely | OUT (campaigns); emailed prepay receipt is a standing proposal |
| AI agent ordering | Agent chat + approvals + API catalog/cart/checkout | ABSENT | Standing proposal only (bring-in inventory) |
| Testing | cargo tests + 49 live shell suites + provider stubs | cargo gate per phase + one-off live proof scripts | Roadmap T1: committed suite library (audit §16) |
| Dashboard | Sales/orders stat cards, attention cards, 7-day chart, ops status | Counts + recent audit + today line (Phase A) | R1: restaurant stat set (today's orders/sales, open sessions, failed jobs, open calls) |
| Admin list pagination | Standard paging everywhere | BUILT (Stage 3 Batch 5): orders, billing and menu items paginate at the configured page size with filter-preserving links | — |
