# Workbook: release scope (takeout switch, invoice fields, Square deferred)

Owner decisions of 2026-12-26 for the first release. OpenSpec change
`release-scope-first-release`. Expected results are written before the build;
§6 records the outcomes.

## 1. Decisions

| # | Decision |
|---|---|
| D-1 | **Takeout is off for this release.** A per-branch on/off setting in admin shop settings. No takeout code or data is deleted. Off means guest takeout pages show a clean "not available" page (EN/JA) and staff takeout screens are gated the same. Dine-in is untouched. Branch 1 is off; suites switch it on for their throwaway branches. REL-16 (privacy notice) and REL-17 (Specified Commercial Transactions Act page) are parked while takeout is off, and reopen if it is switched back on. The note sits next to the setting |
| D-2 | **Invoice fields come from admin.** Each branch sets the issuer name, address, phone and invoice registration number in shop settings. The registration number gets a format hint (T + 13 digits), and a mismatch warns but never blocks. The formal receipt and the refund/return slip print these from the settings. An empty field prints nothing, and no value is ever invented |
| D-3 | **Square is deferred until after the first release** (no sandbox account yet). Stages 1–4 stay in the code, dormant. With no Square credentials configured, no Square UI is reachable anywhere: bill page, refunds, settings |

## 2. What exists before the build

| Area | State |
|---|---|
| Shop settings (`/admin/content/shop`, shop content permission) | Per-branch row in `shop_profile`: shop name, address, phone, opening hours, invoice registration number, business-day changeover. **No issuer name. No takeout switch.** A malformed registration number is a hard validation error (blocks the save) |
| Formal receipt (領収書) | Prints the shop name, then address, phone and 登録番号 when set |
| Refund slip (返金伝票) | Prints **only the shop name**: no address, phone, issuer or registration number |
| Guest takeout | `/takeout…` (menu, item, cart, checkout, done, status, reorder) and `/takeout/b/{code}`. Takeout links on the homepage (three), C-04c and C-07 |
| Staff takeout | Counter entry takeout mode (`?mode=takeout`, `mode=takeout` posts), takeout receipts (`/admin/counter-entry/drafts`, hold, draft delete), the service board's pickup table |
| Square | The bill page's Square form shows only when `SQUARE_*` is configured. The waiting panel shows only with a pending Square payment. Square rows on the dashboard/X/Z show only with Square sales. The webhook answers 404 without a signature key. The start/status/cancel routes exist without credentials (start refuses as "terminal unreachable") |

## 3. Data change (one migration)

`shop_profile` gains:
- `takeout_enabled boolean NOT NULL DEFAULT false`. Every existing and new branch starts off, branch 1 included.
- `invoice_issuer_name text NOT NULL DEFAULT ''`.

## 4. Expected results

### Takeout switch

| ID | Expected |
|---|---|
| RS-01 | Shop settings show a "Takeout orders" switch per branch, off on branch 1. Beside it, a note says that switching it on first needs the privacy notice and the Specified Commercial Transactions Act page reviewed. EN and JA |
| RS-02 | With takeout off, every guest takeout URL (`/takeout`, item, cart, checkout post, add post, line post, done, status GET/POST, reorder post) answers a "Takeout is not available" page in the guest's language, with a link to the top page. No cart line, order or print job is created |
| RS-03 | With takeout off, the homepage, C-04c and C-07 show no takeout link. Dine-in (table QR, menu, cart, order, bill, call staff) works as before |
| RS-04 | **Replaced by the owner, 2026-12-31:** the switch covers guests only; with it off, staff still enter takeout at counter entry, with no table. Until then: with takeout off, counter entry shows no Takeout mode button. `?mode=takeout`, every counter-entry post with `mode=takeout`, the receipts page, hold and draft delete answer the staff "Takeout is switched off for this branch" page (htmx posts redirect to it). No draft, line or order is created. Dine-in counter entry works |
| RS-05 | With takeout off, the service board shows no pickup table |
| RS-06 | Switching takeout on restores every takeout page and link with nothing else changed. The switch is audited (on/off) |
| RS-07 | A shop-settings save that leaves out the switch (an old form or a script) keeps its stored value |

### Invoice fields

| ID | Expected |
|---|---|
| RS-10 | Shop settings carry an "Issuer name" field (the registered name for invoices) in an invoice section, beside the registration number, with help text saying the formal receipt and refund slip print it. Address and phone stay where they are, and the section says that receipts print them |
| RS-11 | A registration number that is not T + 13 digits saves, and the form shows a warning beside the field for as long as the stored value doesn't match. The value is stored exactly as typed (trimmed), never rewritten |
| RS-12 | The formal receipt prints the shop name, then the issuer name, address, phone and `登録番号 …`, each only when set. With all of them empty it prints only the shop name (the layout before this change). The issuer line prints only when it differs from the shop name |
| RS-13 | The refund slip prints the same shop block: the issuer name, address, phone and 登録番号 when set, nothing when empty |
| RS-14 | A save that leaves out the issuer field keeps its stored value |

### Square deferred

| ID | Expected |
|---|---|
| RS-20 | With no `SQUARE_*` configured: the bill page, refund forms, register, dashboard, reports and every settings page contain no Square text or form |
| RS-21 | With no `SQUARE_*` configured: `POST /admin/billing/{id}/square`, `GET …/square/status` and `POST …/square/{pid}/cancel` answer 404. `/square/webhook` answers 404 (already). Nothing is written |
| RS-22 | With Square configured (the square suite's setup), its suite passes unchanged |

## 5. Verification plan

- **Gate:** `scripts/check.sh`.
- **Suites:**
  - cms (shop settings) and staff;
  - printing, including the formal-receipt cases and new captures with the registration number set and empty;
  - takeout with the switch on (the throwaway branch), plus a new section with the switch off;
  - square, counter_entry, dine_in, i18n, and the rest of the battery.
- **Print proof:** captured output (fake printer) of a formal receipt and a refund slip, once with the issuer, address, phone and registration number set and once with them empty.
- **Browser:** shop settings, the guest not-available page, the staff not-available page and the homepage without takeout links, at 390/768/1440 in EN and JA.

## 6. Outcome record

Built and verified 2026-12-26. Every expected result above passed.

| ID | Outcome | Where it is checked |
|---|---|---|
| RS-01 | ✅ The switch and its legal note show in Settings → Shop → Takeout, off on branch 1 | test_cms RS-10/RS-01; browser RS-SET (12 views) |
| RS-02 | ✅ Five GETs show the not-available page. Five posts answer 303 /takeout; an htmx post gets HX-Redirect. No order, print job, cart line or draft is created | test_takeout RS-02; browser RS-GUEST |
| RS-03 | ✅ Dine-in scans and orders. C-07 and C-04c show no takeout link. The homepage has no takeout link and its hero leads to the menu | test_takeout RS-03; test_dine_in DI-32, TA-07; browser RS-HOME |
| RS-04 | ✅ No Takeout button. `?mode=takeout` and the receipts page show the switched-off page; add (plain and htmx), hold and place redirect to it; nothing is written | test_takeout RS-04; browser RS-STAFF, RS-CE |
| RS-05 | ✅ No pickup table while off with nothing waiting (a waiting pickup still shows, so it can be handed over) | test_takeout RS-05 |
| RS-06 | ✅ Off and on through the real form, each audited; the menu and the counter's Takeout button return | test_takeout RS-06 |
| RS-07 | ✅ A save without the takeout section keeps the switch | test_cms RS-07 |
| RS-10 | ✅ The issuer field is in the invoice section | test_cms RS-10; browser RS-SET |
| RS-11 | ✅ `T123` saves as typed, with the warning and no field error; a valid number clears the warning. C-17 was updated from "refused" to this rule | test_cms RS-11, C-17 |
| RS-12 | ✅ Formal receipt: everything set prints issuer, address, phone and 登録番号 under the shop name; everything empty prints none of them and invents nothing | test_printing RS-12 (captured output in the report) |
| RS-13 | ✅ Refund slip: the same block when set, nothing when empty | test_printing RS-13 |
| RS-14 | ✅ A save without the issuer field keeps it | test_cms RS-14 |
| RS-20 | ✅ No Square text on the open and paid bill (with the refund forms), billing, dashboard, cash, closing, reports, shop, printers, setup, orders, branches or staff pages | test_billing RS-20 |
| RS-21 | ✅ Square start, status and cancel and the webhook answer 404; nothing is written | test_billing RS-21 |
| RS-22 | ✅ The square suite passes unchanged with the stub configured (40/40) | test_square |

**Suites (full battery, each on a throwaway branch):**

| Suite | Result | Suite | Result |
|---|---|---|---|
| app_review | 15 | rbac | 172 |
| billing | 70 | reconcile | 31 |
| branches | 54 | register | 43 |
| cms | 34 | reskin | 45 |
| counter_entry | 35 | square | 40 |
| dashboard | 61 | staff | 39 |
| dine_in | 96 | stock | 29 |
| i18n | 25 | takeout | 52 |
| kitchen | 40 | tamper | 111 |
| locking | 14 | tax | 7 |
| menu | 40 | ux_wave2 | 45 |
| options | 21 | ux_wave3 | 18 |
| printer_settings | 21 | ux_wave4 | 36 |
| printing | 71 | ux_wave5 | 44 |

All passed, with 0 failures. Suites that make their own fixture branches and use takeout there (branches SA-5, reconcile, ux_wave5 G9) now switch takeout on for those throwaway branches. DI-32 and TA-07 now expect the takeout exit only while branch 1's takeout is on.

**Browser:** `scripts/rs_browser_proof.py`, 30/30 at 390/768/1440 in EN and JA. The branch-1 guard was untouched.

**After:** the fixtures were cleaned, and the showcase checked: branch 1 has 43 items, 8 categories, 18 tables, Timmur, 5 active staff, takeout off and admin lang ja. The branch-1 fingerprint equals the baseline taken after migration 71.
