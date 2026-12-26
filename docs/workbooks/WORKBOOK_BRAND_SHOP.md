# Workbook: Brand and shop content (phase 4)

OpenSpec change: `openspec/changes/phase-4-brand-and-shop/`. Audit items B8, I18N-1, I18N-24, REL-5/6. Decisions D2, D3 (`docs/AUTONOMOUS_DECISIONS_2026-12-26.md`).

## 1. Expected results

| ID | Check | Expected |
|---|---|---|
| BS-01 | Migration on the dev DB (after a proven backup) | Ten `landing_*` text columns (`NOT NULL DEFAULT ''`) and `landing_story_item_id` (nullable, `ON DELETE SET NULL`) exist on `shop_profile`; existing rows keep their data |
| BS-02 | Settings → Shop, account with settings permission | A "Homepage" section shows tagline, hero title, story title, story text, marquee (JA and EN each) and a searchable story-photo select of the branch's items with a photo |
| BS-03 | Save the homepage copy | Values saved; the homepage shows them on the next load; one audit row for the save |
| BS-04 | Over-long input (tagline over 80 characters, story over 1,200) | Refused with a field message in the admin's language; nothing saved |
| BS-05 | Account without settings permission posts the form | 403; nothing saved |
| BS-06 | Showcase homepage, EN and JA | Same tagline, hero, story and marquee as before this change (screenshots compared) |
| BS-07 | A branch with empty copy fields (scratch branch made default for the check, then restored) | Shop name and the neutral hero title; no tagline, story or marquee block; no showcase-shop words in the HTML |
| BS-08 | EN guest, profile with JA copy only | JA copy shown (fallback), never blank |
| BS-09 | Story photo | Chosen item's photo; with none chosen, the hero photo; no query by dish name remains in `home.rs` |
| BS-10 | Guest titles | An info page's `<title>` contains the shop profile's name; no literal "Timmur" in `views/customer` |
| BS-11 | Staff titles and brand | Staff pages, login, kitchen and service titles end with "TIMuRu"; the top bar and login card say TIMuRu; no literal "Timmur" in `views/staff` or `staff_text.rs` |
| BS-12 | Guest catalogue | `customer_text.rs` holds no shop story, tagline or marquee; the hero default is neutral |
| BS-13 | `scripts/lint_templates.py` | 0 findings; allowlist names TIMuRu, not Timmur |
| BS-14 | `cleanup_fixtures.sh` after the suites | Showcase copy present on branch 1 |
| BS-15 | Docs | CLAUDE.md showcase line names the shop "Timmur" and the product TIMuRu; PRODUCT.md and COPY_GUIDE agree |
| BS-16 | Browser: Settings → Shop and the homepage at 390/768/1440, EN and JA | No overflow; the form's submit disables in flight |
| BS-17 | `scripts/check.sh`; suites cms, branches, i18n, rbac, reskin, staff | All pass, 0 failed |

## 2. Outcomes (2026-12-26 01:50–02:30 JST)

| ID | Result | Evidence |
|---|---|---|
| BS-01 | PASS | Migration 0066 applied at restart (proven backup `restaurant_order-20261226-014423.sql` taken just before); 11 `landing_*` columns; other profile data unchanged |
| BS-02 | PASS | cms suite: fields, combobox and `hx-disabled-elt` present; the shop page links to the page |
| BS-03 | PASS | cms suite: saved words appear on the next homepage load; one `shop_profile.update` audit row |
| BS-04 | PASS | cms suite: an 81-character tagline and a story item from another branch are refused with field messages; nothing saved |
| BS-05 | PASS | cms suite: a new account (default role, no content permission) gets 403 on GET and POST; nothing saved |
| BS-06 | PASS | Homepage before/after at 390/768/1440 EN/JA: title, tagline, hero, band, story, story photo, prices identical (`homeshots.py`) |
| BS-07 | PASS | Empty copy: shop name title, neutral hero (EN "Order at your table or for takeout", JA 「テーブルでもテイクアウトでも、ここからご注文」), no tagline, band or story, 0 showcase words |
| BS-08 | PASS | JA-only tagline and story shown to an English guest |
| BS-09 | PASS | Story photo from item 2042 (the showcase choice); none chosen → hero photo; `item_image_path` by name removed |
| BS-10 | PASS | Guest base title default is the catalogue's; info page title "<page> \| <shop name>"; no "Timmur" literal under `views/customer` |
| BS-11 | PASS | Staff layout, login, kitchen and service titles and the error-page title say TIMuRu; `ui_timuru_admin` updated |
| BS-12 | PASS | `landing_title/tagline/story_body/marquee` removed from the guest catalogue; hero and story-heading defaults neutral |
| BS-13 | PASS | lint 0 findings; allowlist TIMuRu; the ux_wave3 lint probe updated |
| BS-14 | PASS | `cleanup_fixtures.sh` runs `showcase_shop_copy.sql` (idempotent: second run UPDATE 0) and reports the copy |
| BS-15 | PASS | CLAUDE.md showcase line, PRODUCT.md and COPY_GUIDE C11 updated |
| BS-16 | PASS | Settings page at 390/768/1440 EN/JA: no overflow, 16 px fields on touch, pairs side by side from 768; the combobox overflowed its section by 16 px at 390 and was fixed (global `min-width: 0`) |
| BS-17 | PASS | check.sh ALL CHECKS PASSED; branches 54, i18n 24, rbac 153, reskin 45, staff 36, ux_wave3 18, dashboard 61, cms 29, all 0 failed |

