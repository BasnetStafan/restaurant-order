# Tasks

## 1. Workbook

- [x] 1.1 Write `docs/workbooks/WORKBOOK_BRAND_SHOP.md` with expected results (BS-01…) for every scenario. Verify: every scenario maps to a BS ID

## 2. Data and settings

- [x] 2.1 Migration: homepage copy columns and the story item on `shop_profile`; model and repository read/write. Verify: `touch app/src/lib.rs`, build, migration applies on the dev DB after a proven backup
- [x] 2.2 Settings → Shop: a "Homepage" section with the ten fields (JA and EN) and the story photo combobox; caps; audit row. Verify: cms suite; browser at 390/768/1440 EN/JA

## 3. Guest and staff surfaces

- [x] 3.1 Homepage renders profile copy with fallbacks; blocks hide when empty; story photo from the chosen item or the hero; no lookup by dish name; catalogue keeps neutral defaults only. Verify: BS cases on the showcase and on a scratch branch with empty copy
- [x] 3.2 Titles and brand: guest titles from the shop name; staff layout, login, kitchen, service say TIMuRu; lint allowlist. Verify: grep of rendered pages; i18n and reskin suites

## 4. Showcase and docs

- [x] 4.1 `scripts/showcase_shop_copy.sql` (run once after a proven backup) and the cleanup re-apply. Verify: showcase homepage looks as before (screenshots before and after)
- [x] 4.2 Docs: CLAUDE.md showcase line, PRODUCT.md, COPY_GUIDE. Verify: no doc says the showcase shop is TIMuRu

## 5. Verify and record

- [x] 5.1 `scripts/check.sh`; suites cms, branches, i18n, rbac, reskin, staff standalone; cleanup and the showcase check. Verify: 0 failed
- [x] 5.2 Workbook outcomes, self-review, phase-4 snapshot tree, decisions log. Verify: workbook complete
