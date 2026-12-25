# Workbook — Public homepage (TIMuRu)

Owner direction (2026-12-16): mock V1 "Heritage" chosen as the
base, modernised, with moving UI. Research basis:
HOMEPAGE-RESEARCH (programme folder) and the five mocks in
`docs/homepage-mockups-2026-12-16/`.

## Scope

Rebuild the customer landing page (`GET /`, `customer/pages/home.html`)
from a signpost into the restaurant's public homepage. No other
surface changes; dine-in stays per-table QR only (no table token
is ever minted or exposed here); takeout is the ordering CTA.

## Page structure (top to bottom)

1. **Notice band** — published DB notices via the existing
   `menu_notices()` (same source as the menus); renders only
   when a notice exists.
2. **Sticky header** — shop name (profile), language toggle
   (the dine-in layout's `/lang` POST forms), takeout button.
   Translucent, blur, shrinks shadow on scroll (CSS only).
3. **Hero** — full-bleed dish photo (existing `hero_image`),
   dark gradient, kicker + big title + the existing dine-in
   guidance line + CTAs: Order takeout (primary), See the menu
   (anchor to signatures). Motion: slow Ken Burns zoom on the
   photo; title lines fade-up staggered on load.
4. **Marquee** — infinitely scrolling dish-word strip
   (STEAM MOMO • DAL BHAT • SEKUWA • THUKPA • TANDOORI •
   CHOWMEIN • LASSI), CSS animation, duplicated track.
5. **Signatures** — items with highlight = `recommended`
   (today: Dal Bhat Set, Tandoori Chicken) as large cards:
   photo, name, description, price. Data-driven; section
   hides when empty.
6. **Story** — brand story (new customer_text, EN+JA) beside
   a photo (Dinner Thali Set's photo; falls back to hero).
7. **Popular** — highlight = `popular` items (today: Butter
   Chicken, Steamed Momo, Cheese Naan) as compact cards
   linking to `/takeout`.
8. **Visit** — shop profile fields (address / phone /
   opening hours), each rendered only when set, plus the
   CMS info-page links. No invented facts: branch 1's profile
   currently has name only, so the section stays slim until
   the profile is filled in admin.
9. **Footer** — shop name + hours when set.

## Motion rules

- CSS-first keyframes (Ken Burns, marquee, fade-up) +
  IntersectionObserver reveal-on-scroll for sections/cards.
- Reveal hiding applies ONLY when JS + IO are available and
  the visitor has no reduced-motion preference (a `motion-ok`
  class on body gates the hidden state). No-JS = everything
  visible. `prefers-reduced-motion: reduce` stops all of it.
- No new JS libraries; one guarded block in `app.js`.

## Data / code changes

- `menu_repository::highlighted_items(pool, branch_id, kind)`
  → name/name_en/description/description_en/price/image rows;
  `menu_repository::item_image_path(pool, branch_id, name_en)`
  for the story photo.
- `HomeTemplate` gains: notices, signatures, popular,
  story_image. Controller resolves language per field
  (existing `pick_text` pattern) and formats prices.
- `customer_text` gains: landing_tagline, landing_hero_title,
  landing_see_menu, landing_signatures_title,
  landing_popular_title, landing_story_title,
  landing_story_body, landing_visit_title (EN+JA).
- CSS: a `.home-*` block in `views/assets/css/design.css`
  following the existing `.customer-body` conventions.

## Expected results

- `scripts/check.sh` — ALL CHECKS PASSED.
- `test_i18n.sh` stays green: the EN guidance sentence
  "scan the QR code at your table" and its JA equivalent
  remain verbatim on the page.
- `test_dine_in.sh` landing checks stay green.
- Browser proof (Playwright, real Chromium): desktop,
  tablet (768), phone (390) screenshots; hero/marquee/reveal
  motion captured in a short recording; no horizontal
  overflow at any width; sections with empty data (visit)
  render cleanly.
- Unconfigured/empty states: no notices → no band; no
  recommended items → no signatures section; profile fields
  empty → visit shows info links only.
