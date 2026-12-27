# Workbook — homepage search and sharing (2026-12-27)

Owner request: everything the site needs to be found in search,
**for the homepage only**. The information, ordering and admin
pages are unchanged. Suite: `scripts/test_homepage_seo.sh`.

Decisions:
- All words come from shop data (shop name, homepage words,
  profile, categories, prices). Nothing is invented; an unset field
  is left out.
- Each language gets an address: `/` (Japanese for a visitor who
  states no preference) and `/?lang=en`. `?lang=` counts on the
  homepage only, beats the remembered choice for that request and
  is never stored; the toggle works as before.
- Addresses are built on `public_base_url`, so the old and new
  domains both name one official address.
- No migration and no new dependency.

| # | Check | Expected | Outcome |
|---|---|---|---|
| SEO-01 | Title and description | Homepage title is "shop name \| tagline" (a neutral phrase when no tagline is set); one non-empty description, at most 160 characters EN / 120 JA | PASS |
| SEO-02 | Language addresses | `/?lang=en` is English and `/?lang=ja` Japanese whatever the browser or remembered choice; another value is ignored; no choice is stored | PASS |
| SEO-03 | Toggle | From `/?lang=en`, the Japanese button gives the Japanese homepage | PASS |
| SEO-04 | Canonical and alternates | Canonical is `public_base_url` + `/` (JA) or `/?lang=en` (EN), unaffected by other query values; ja, en and x-default alternates on both | PASS |
| SEO-05 | Sharing card | og: title, description, address, site name, locale and an absolute picture address that answers 200 | PASS |
| SEO-06 | Structured data | One valid JSON-LD Restaurant: name, address and phone only when set, price range from visible dishes; shop text cannot close the script element | PASS |
| SEO-07 | robots.txt | 200 text/plain, allows crawling, names the sitemap; sets no cookie | PASS |
| SEO-08 | sitemap.xml | 200 application/xml, well formed, lists only the homepage's two language addresses; sets no cookie | PASS |
| SEO-09 | Search Console | `google_site_verification` in config.toml adds Google's ownership tag to the homepage; unset adds nothing | PASS |
| SEO-10 | Nothing else changes | `/info`, `/menu` and `/takeout` carry none of these tags and ignore `?lang=`; the homepage looks the same at 390/768/1440 in EN and JA with no console errors | PASS |

Outcome (2026-12-27): lint, fmt, clippy, unit tests (219), docs and
audit clean; `test_homepage_seo.sh` 43/43 (dev settings, then a
public address with an ownership token), homepage suite 60/60, i18n
suite 25/25. Browser at 390/768/1440 in EN and JA: no overflow, no
console errors. Awaiting the owner's approval; not committed.
