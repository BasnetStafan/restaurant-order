# Proposal: Phase 4 brand and shop content

## Why

TIMuRu is a product installed for many shops (PRODUCT.md, decision D2: one installation per shop). The release audit of 2026-12-25 (B8, I18N-1, I18N-24, REL-5/6) found one restaurant's identity compiled into the product: the guest catalogue holds that shop's tagline, hero line, Kathmandu story and momo marquee; the guest and staff `<title>`s, the staff brand and the login card print the literal "Timmur"; and the homepage looks up the story photo by one shop's dish name ("Dinner Thali Set"). Any other shop installing TIMuRu would show this restaurant's name and story. Decision D3: TIMuRu is the product, and the shop name is shop-profile data (today "Timmur" for the showcase shop).

## What Changes

- **Shop homepage copy becomes shop-profile data**, edited in Settings → Shop, in Japanese and English: tagline, hero title, story title, story text, marquee text, and the story photo (chosen from the branch's items with a photo). Empty fields fall back to neutral product defaults (hero title) or hide their block (tagline, story, marquee).
- **The guest catalogue keeps only product copy**: the shop-specific landing strings are replaced by neutral defaults.
- **Titles and brand**: guest page titles use the shop name; the staff shell, login card, kitchen and service titles say "TIMuRu" (the product the staff are signed in to).
- **The story photo lookup by dish name is removed**: the chosen story item's photo, else the hero photo.
- **Showcase data**: the showcase shop's current homepage copy moves into its shop profile (branch 1), so the showcase page looks as it does today; `cleanup_fixtures` keeps it.
- **Docs alignment**: CLAUDE.md, PRODUCT.md and the copy guide say what the product is and what the showcase shop is called; the template lint's allowlist names TIMuRu.

Not in this change: a per-shop logo upload (the bundled logo stays for web and receipt; logged as open), multi-tenant hosting.

## Capabilities

### New Capabilities
- `shop-brand`: what is product identity and what is shop data on guest and staff surfaces.

### Modified Capabilities
- None.

## Impact

- One migration: homepage copy columns and a story item on `shop_profile`.
- `app/src/controllers/home.rs`, `views/customer/pages/home.html`, `views/customer/layouts/base.html`, staff layout, login, kitchen and service templates; Settings → Shop form and handler; `customer_text.rs` landing strings; `staff_text.rs` new form labels.
- `scripts/cleanup_fixtures.sql` (showcase copy), `scripts/lint_templates.py` (allowlist), docs.
- Suites: cms, branches, i18n, rbac (settings), reskin.
