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

## 2. Outcomes

(recorded as tasks complete)
