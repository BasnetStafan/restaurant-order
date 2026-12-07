# TIMuRu — Feature Matrix

| | |
|---|---|
| **Document status** | The state of every feature against `RESTAURANT_ORDER_SPEC.md` rev 2.0 |
| **Revision** | 2.0 · 2026-12-05 |
| **Baseline** | Code at `6123489` plus the uncommitted U-1…U-18 admin fixes |

**State key**

| State | Meaning |
|---|---|
| ✅ **Built** | Live and covered by a suite |
| 🟡 **Gap** | Built, but differs from the spec; see the DV id |
| 🔴 **Removing** | Still in the code, but no longer in the spec |
| 🔵 **Planned** | In the spec, not built yet; scheduled in `WORKBOOK_SPEC_ALIGNMENT.md` |
| ⚪ **Future** | Not in scope until the owner approves it |
| ⛔ **Out** | Deliberately excluded |

---

## 1. Customer ordering

| Feature | State | Spec | Notes |
|---|---|---|---|
| Table QR entry (hash-only tokens) | ✅ Built | §5.2 | One live session per table; inactive table or branch refuses |
| Shared table cart, rounds | ✅ Built | §5.2 | Every phone at the table sees every round |
| Menu: categories, 2-level subcategories | ✅ Built | §5.1 | |
| Photos, highlight badges | ✅ Built | §5.1 | One image per item with thumbnail and medium copies |
| Option groups (single/multi, min/max, required) | ✅ Built | §5.1 | Line price floored at ¥0 |
| Availability windows (dates, weekdays, hours) | ✅ Built | §5.1 | Evaluated in one place, JST |
| Sold out (manual or stock 0) | ✅ Built | §5.1 | |
| Allergy / line notes | ✅ Built | §5.1 | Highlighted on tickets |
| JA/EN toggle | ✅ Built | §5.1 | Shared across dine-in and takeout |
| Order history and reorder | ✅ Built | §5.1 | Skips deleted items and custom lines |
| Call staff | ✅ Built | §5.2 | |
| Request bill → frozen itemised bill | ✅ Built | §5.2 | Tax per rate shown |
| Pay at register (intent shown to staff) | ✅ Built | §5.2 | The only dine-in payment path |
| Pay by phone (online payment), split by phone | 🔴 Removing | §10 | DV-18; code removed 2026-12-06, awaiting review |
| Takeout: cart, name + phone, pickup number | ✅ Built | §5.3 | `T-001…` per branch per business date |
| Takeout: pay at pickup | ✅ Built | §5.3 | |
| Takeout: online prepay + sweeper | 🔴 Removing | §10 | DV-18; code removed 2026-12-06, awaiting review |
| Takeout status page (number + phone) | ✅ Built | §5.3 | |
| Takeout entry per branch | 🟡 Gap | §5.3 | DV-5; built 2026-12-07 (`/takeout/b/{code}`), awaiting review |
| Tax by consumption mode (dine-in 10%) | 🟡 Gap | §5.4 | DV-2; built 2026-12-06, awaiting review |
| Shop info pages and notices | ✅ Built | §7.11 | |
| Favourites | ⛔ Out | — | Removed 2026-11-14 |
| Customer accounts, loyalty | ⛔ Out | §16 | |
| Delivery | ⛔ Out | §16 | |
| Dish feedback / reviews | ⚪ Future | — | |

## 2. Kitchen and floor

| Feature | State | Spec | Notes |
|---|---|---|---|
| Single status machine + status history | ✅ Built | §6.2 | `order_status_events` |
| Orders board (filters, search, pagination) | ✅ Built | §7.3 | |
| Board tab counts over all results | 🟡 Gap | §7.3 | DV-8; built 2026-12-07, awaiting review |
| Kitchen display (3 columns, ageing, urgent) | ✅ Built | §7.4 | |
| Service view (pickup, serve, calls) | ✅ Built | §7.5 | |
| Urgent priority | ✅ Built | §6.2 | |
| Cancel with reason (placed, cooking) | ✅ Built | §6.2 | |
| Cancel of served/ready restricted to comps | 🟡 Gap | §6.2 | DV-3; built 2026-12-06, awaiting review |
| One status vocabulary | 🟡 Gap | §6.2 | DV-7; built 2026-12-07, awaiting review |
| Payment-alerts panel | 🔴 Removing | §10 | DV-18; code removed 2026-12-06, awaiting review |
| Staff calls expire at day end | 🟡 Gap | §4.3 | DV-6; built 2026-12-07 (day rollover), awaiting review |

## 3. Register and billing

| Feature | State | Spec | Notes |
|---|---|---|---|
| Counter entry: dine-in into the table session | ✅ Built | §7.6 | Same pipeline as phone orders |
| Counter entry: takeout drafts, hold and recall | ✅ Built | §7.6 | |
| Hold refuses an empty draft | 🟡 Gap | §7.6 | DV-10; built 2026-12-07, awaiting review |
| Line discount, per-line eat-in/takeout, custom items | ✅ Built | §7.6 | The eat-in default changes with DV-2 |
| Quick-cash keys add to tendered | 🟡 Gap | §7.6 | DV-11; built 2026-12-07, awaiting review |
| Counter takeout: Pay now or Pay at pickup | 🔵 Planned | §7.6 | DV-19; built 2026-12-06, awaiting review |
| Billing floor with arrangeable tiles | ✅ Built | §7.7 | |
| Natural table sort | 🟡 Gap | §7.7 | DV-12; built 2026-12-07, awaiting review |
| "Bill started" label for staff starts | 🟡 Gap | §7.7 | DV-13; built 2026-12-07, awaiting review |
| Bill discount (yen / %, label) | ✅ Built | §8.3 | |
| Counter payments: cash, external card | ✅ Built | §8.4 | |
| Counter split payment (several parts per bill) | 🟡 Gap | §5.2 | DV-20; built 2026-12-06, awaiting review |
| Unlock, void, item return | ✅ Built | §8.5 | `register_admin` |
| Comp (remove from unpaid bill) | 🔵 Planned | §8.5 | DV-3; built 2026-12-06, awaiting review |
| Receipt with tax per rate and ※ marks | ✅ Built | §8.6 | |
| Cash ledger: float, in, out, drawer | ✅ Built | §7.8 | |
| X-check / Z-close, business-day cutoff | ✅ Built | §4.3 | |
| Z-close confirms open sessions | 🟡 Gap | §4.3 | DV-6; built 2026-12-07, awaiting review |

## 4. Money and reporting

| Feature | State | Spec | Notes |
|---|---|---|---|
| Integer yen, tax-inclusive, floor once per class | ✅ Built | §3.1 | |
| Snapshot order lines | ✅ Built | §3.1 | |
| Bill freeze | ✅ Built | §6.1 | |
| Bill discount split across rates (receipt) | ✅ Built | §8.3 | |
| Table-bill discounts in reports and closing | 🟡 Gap | §8.3 | DV-1; built 2026-12-06, awaiting review |
| Reports reconcile with receipts (M5) | 🟡 Gap | §3.1 | DV-22; built 2026-12-06, awaiting review (`scripts/test_reconcile.sh` 24/0, voids included) |
| Dashboard | ✅ Built | §7.12 | |
| Day, items, categories, date-range reports | ✅ Built | §7.12 | |
| Audit log with CSV export | ✅ Built | §7.12 | |
| Online refunds | ⛔ Out | §10 | No online payments |

## 5. Menu and stock

| Feature | State | Spec | Notes |
|---|---|---|---|
| Categories: short name, code, colour, system "Uncategorised" | ✅ Built | §7.9 | Delete moves items |
| Items: code, barcode, cost price, image | ✅ Built | §7.9 | Deactivated, never deleted |
| Item tax class | 🔵 Planned | §5.4 | DV-2; built 2026-12-06, awaiting review (form, quick register, CSV with the old `tax_rate` header accepted) |
| Option registry | ✅ Built | §7.9 | |
| Bulk edit, CSV import (preview/confirm) and export | ✅ Built | §7.9 | |
| Item stock with ledger, low-stock alert | ✅ Built | §6.3 | |
| Ingredient / recipe stock | ⚪ Future | §16 | |
| Size variants with their own price | ⚪ Future | §16 | Sizes are option values today |

## 6. Tables, content, settings

| Feature | State | Spec | Notes |
|---|---|---|---|
| Tables: create, rename, regenerate, activate; never deleted | ✅ Built | §7.10 | |
| Table QR opens the menu from a phone camera | 🟡 Gap | §5.2 | DV-21; the QR holds a relative link |
| QR sheet (branch name when several branches) | ✅ Built | §7.10 | |
| Shop profile per branch (invoice number, day start) | ✅ Built | §7.11 | |
| Notices, info pages | ✅ Built | §7.11 | |
| Printer settings page (TCP / CloudPRNT) | ✅ Built | §7.13 | |
| Branches: CRUD, switching | ✅ Built | §11 | |
| Branch access by role | 🟡 Gap | §7.1 | DV-4; built 2026-12-07, awaiting review |
| Staff accounts, 11 keys, 7 roles, guards | ✅ Built | §7.1 | |
| Staff list pagination | 🟡 Gap | §7.13 | DV-14; built 2026-12-07, awaiting review |
| Own password change, session revoke | ✅ Built | §7.1 | |
| Staff UI in EN and JA | 🟡 Gap | §3.4 | DV-16; D-8 strings swept 2026-12-07, awaiting review; English remains on pages outside that list |

## 7. Platform

| Feature | State | Spec | Notes |
|---|---|---|---|
| LAN server, one binary + PostgreSQL | ✅ Built | §2.5 | |
| Print worker, retries, reprint and cancel tickets | ✅ Built | §9 | |
| CloudPRNT polling | ✅ Built | §9 | |
| CSRF, double-submit guard, IP allowlist, login throttle | ✅ Built | §12 | |
| Template lint gate | ✅ Built | §14 | Uncommitted (usage hunt) |
| Reconciliation suite | 🔵 Planned | §14 | `test_reconcile.sh` |
| Source hygiene (no outside names) | 🟡 Gap | §3.4 | DV-17; code, views, scripts and main docs done 2026-12-07, awaiting review; migrations and older workbooks keep history |
| Dependency audit clean | 🟡 Gap | — | `cookie` and `url` advisories |
| Operations runbook (install, backup, outage drills) | 🔵 Planned | — | Not yet written |
| Cloud-hosted server | ⛔ Out | §16 | |
