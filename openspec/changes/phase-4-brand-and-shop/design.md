# Design: Phase 4 brand and shop content

## Context

`shop_profile` is one row per branch (migration 0033) with name, phone, address, hours and the invoice number, edited in Settings → Shop (`views/staff/pages/shop_settings.html`, `controllers/staff/shop.rs` or equivalent). The homepage (`controllers/home.rs`) reads `customer_chrome` for the name and contact lines and the catalogue (`customer_text.rs`) for every other word. Decisions D2 and D3 apply.

## Decisions

1. **Columns, not a CMS page.** Ten text columns on `shop_profile` (`landing_tagline`, `landing_hero_title`, `landing_story_title`, `landing_story_body`, `landing_marquee`, each with an `_en` twin), `NOT NULL DEFAULT ''`, plus `landing_story_item_id BIGINT NULL REFERENCES menu_items(id) ON DELETE SET NULL`. The homepage needs a fixed set of fields with simple fallbacks; content pages are for free-form pages. Lengths are capped in the handler (tagline 80, titles 120, story 1,200, marquee 200 characters).
2. **Language fallback.** EN shows the `_en` value when it is not blank, else the Japanese value (the existing rule for item names).
3. **Neutral defaults.** The catalogue keeps `landing_hero_title` as a neutral product line (EN "Order at your table or for takeout", JA 「テーブルでもテイクアウトでも、ここからご注文」), and drops the shop-specific tagline, story and marquee strings. `landing_title` goes: the page title is the shop name.
4. **Story photo.** A select of the branch's active items that have a photo (combobox pattern, because the list is long). Empty → hero photo.
5. **Showcase data.** The showcase shop's current copy (today in the catalogue) is written into branch 1's profile by a one-off SQL script (`scripts/showcase_shop_copy.sql`), run once after a proven backup; `cleanup_fixtures.sql` re-applies it when a suite has blanked it. Fresh installations (provision) get empty fields.
6. **Staff product name.** The literal "TIMuRu" in the staff layout, login, kitchen and service titles (it is on the copy guide's product-name allowlist; the lint allowlist swaps "Timmur" for "TIMuRu"). `ui_timuru_admin` becomes "{} — TIMuRu Admin" / 「{} — TIMuRu 管理画面」.
7. **Audit.** The shop save handler already writes an audit row; the new fields ride along in it.

8. **Own page (built, D23).** The homepage words are edited on their own page, `/admin/content/homepage`, linked from Settings → Shop, rather than as a section of the shop form: a shop-form post can then never blank them. Same content permission and audit action.

## Risks / Trade-offs

- [Suites that read the shop page or the homepage] → run cms, branches, i18n, rbac, reskin standalone.
- [Logo stays bundled] → logged as an open item for the owner (a per-shop logo needs an upload and a receipt raster path).
