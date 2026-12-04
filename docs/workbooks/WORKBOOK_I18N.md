# WORKBOOK_I18N — W3: admin i18n framework (framework + shell pilot)

Design and expected results for the platform programme's W3
workstream, written before the build (Basnet's workbook-first
rule). The full admin sweep is W11; this workbook covers only
the machinery and the shell pilot. Suite: `scripts/test_i18n.sh`
(checks I18N-01..I18N-12 below).

## 1. Current state (AUDIT §7, verified on the tree)

- Customer surface: bilingual today. `app/src/customer_text.rs`
  resolves a `UiText` struct of `&'static str` fields per render
  from the phone session's `lang` key (`POST /lang`,
  `POST /takeout/lang`); DB content carries `*_en` columns with
  fallback to Japanese. **Untouched by W3.**
- Staff surface: 100% hardcoded English — ~35 templates, view
  models, flash/validation messages. No staff language key, no
  switcher, no text struct.
- The shared staff layout is `views/staff/layouts/base.html`;
  35 of 37 staff pages extend it (login and the styled error
  page stand alone). Every page struct repeats the layout's
  fields (`staff_name`, `branches`, `branch_id`, `nav`,
  `nav_access`, ...) and Askama resolves the layout's variables
  from the page's own struct — the pattern W1 (branches) and
  W2 (nav_access) already used to plumb layout data.

## 2. Catalogue design: `app/src/staff_text.rs`

Mirrors `customer_text.rs` exactly in shape:

- `pub enum Locale { En, Ja }` — the staff locale. `Locale::parse`
  accepts only the exact stored strings `"en"` / `"ja"`;
  **anything else (missing, empty, bogus) resolves to `En`** —
  the fallback is total, so no stored or submitted value can
  break a render.
- `pub struct StaffText` — one `&'static str` field per shell
  string; **the field name is the catalogue key**. Keys are
  snake_case, grouped by prefix:
  - `shell_*` — layout chrome shared by every admin page
    (skip link, menu toggles, nav search, brand suffix,
    `<html lang>` value, title suffix).
  - `nav_*` — sidebar section headings and links.
  - `side_*` — sidebar foot (branch label, change password,
    log out, storefront link, the language switcher itself).
  - `home_*` — the dashboard page (heading, home-tile labels
    and descriptions, built in the controller from the
    catalogue exactly as the tiles are built today).
  - `login_*` — the standalone login page.
  The struct also carries `ja: bool` and `locale: &'static str`
  so templates can mark the switcher's active side.
- `pub fn texts(locale: Locale) -> StaffText` — the single
  lookup every template and view model uses. Each field is
  built through `pick(en, ja, locale)`: the JA string when the
  locale is Ja **and the JA entry is non-empty**, otherwise
  the EN string. A missing JA translation therefore degrades
  to English per-string — never blank, never a panic. (Unit
  tests pin `pick` and `Locale::parse` directly.)
- Staff-facing messages for the pilot surfaces: the two login
  messages gain JA counterparts in `messages.rs`
  (`STAFF_LOGIN_FAILED_MESSAGE_JA`,
  `STAFF_LOGIN_THROTTLED_MESSAGE_JA`); the login controller
  picks the pair member by locale. Deeper message conversion
  is W11.

## 3. Locale resolution and persistence

Resolution order for one staff request:

1. The staff session key `staff_lang` (`"en"` / `"ja"`), when
   present and valid — an explicit choice this session.
2. The account's stored preference, `staff.lang` — applied by
   seeding the session at login (step 1 then covers the rest
   of the session).
3. Default: **English**. A fresh session renders English, so
   the existing suites (which scrape English admin labels)
   keep passing unchanged; nothing flips any default (R3).

Write paths:

- `POST /admin/lang` (form field `lang`): resolves the value
  (bogus → En), stores it in the session, and — when signed
  in — persists it to `staff.lang`. Redirects back to the
  referring admin page (the `Referer` path when it is an
  `/admin` path, else `/admin`), mirroring the branch
  switcher's shape. CSRF is the middleware's injected field,
  as for every staff form. Works signed-out too (session
  only), so the login page carries the switcher.
- Login (`POST /admin`): if the fresh session already carries
  a valid `staff_lang` (chosen on the login page), it wins
  and is written back to `staff.lang` when it differs; else
  the session is seeded from `staff.lang`. A fresh sign-in
  also drops any previous branch selection (existing W1
  behaviour, unchanged).
- Logout deletes the whole session (existing behaviour); the
  next login re-seeds from `staff.lang` — that is what makes
  the preference survive logout/login (I18N-06).

Migration **35**: `ALTER TABLE staff ADD COLUMN lang TEXT;`
(nullable; NULL = no stored preference = English). Values are
validated in code on every read and write (`Locale::parse`),
so no CHECK constraint is needed — the same posture as
`staff.role` (migration 34). `Staff` and `StaffIdentity` gain
`lang: Option<String>`; the identity read and the two
auth-row reads select it; `staff_repository::set_lang` is the
only writer besides the column's own default.

The customer surface's key stays `lang` in the same session
record; the staff key is `staff_lang`. Distinct keys, no
cross-talk by construction (I18N-08 proves it over HTTP).

## 4. Shell conversion (the pilot)

- `views/staff/layouts/base.html`: every literal goes behind
  `text.*` — skip link, brand suffix, menu toggles, nav
  search placeholder/aria, nav aria-label, all sidebar
  headings and links, the no-match line, the branch label,
  change-password / log-out / storefront, `<html lang>`, and
  the title suffix. The language switcher (two submit
  buttons, EN / 日本語， the current side marked) sits in the
  sidebar foot above the branch form. Page `<title>` blocks
  stay each page's own until W11, except the dashboard's.
- Every template struct whose page extends the layout gains
  `pub text: crate::staff_text::StaffText`, and every
  construction site sets it from
  `crate::session::staff_text(&session).await` — the same
  mechanical plumbing W1 did for `branches`. Page bodies are
  NOT converted (W11); a non-pilot page in JA shows a JA
  shell around its English body, by design.
- Dashboard (`/admin` home): heading, the 14 home tiles
  (labels + descriptions built from the catalogue in the
  controller; `HomeTile.label/description` become `String`),
  the aria label, and the date line (see §5).
- Login page: heading, field labels, required badges, submit
  button, the two failure messages, `<html lang>`, and the
  switcher under the form.

## 5. Dates, numbers, currency in the shell

- Dashboard date: `staff_text::format_today(locale)` over
  `models::jst::jst_today()`. EN keeps today's exact format
  (`%A, %B %-d, %Y`, e.g. "Thursday, December 3, 2026"). JA
  renders `2026年12月3日（木）` — year/month/day numerals with
  the weekday kanji from a fixed table (chrono's `%a` is
  English-only).
- The shell shows no money figures; where the wider admin
  does, `pricing::display_price` is already locale-neutral
  (¥-prefixed in both locales, as on the customer surface).
  No number-format fork is introduced.

## 6. Japanese terminology (shell)

Keigo-neutral business register, plain です・ます-free label
style as POS chrome conventionally uses (short noun labels).
Standard terms follow the Airレジ guide's generic industry
vocabulary (no branding, no copied sentences):

| Key | EN | JA |
|---|---|---|
| nav_dashboard | Dashboard | ダッシュボード |
| nav_orders | Orders | 注文 |
| nav_counter_entry | Counter Entry | 注文入力 |
| nav_billing | Billing | 会計 |
| nav_items | Items | 商品 |
| nav_categories | Categories | カテゴリー |
| nav_reports | Sales Reports | 売上レポート |
| home tile checks & closing | Checks & closing | 点検・精算 |
| nav_tables | Tables | テーブル |
| side_log_out | Log out | ログアウト |
| login_title | Log in | ログイン |

## 7. Expected results — `scripts/test_i18n.sh`

- **I18N-01** Fresh login renders the EN shell: `lang="en"`,
  "Dashboard", "Log out", tile "Order entry (tables)".
- **I18N-02** `POST /admin/lang` `lang=ja` redirects back to
  the referring page; `/admin` then renders the JA shell:
  `lang="ja"`, ダッシュボード, ログアウト, ホーム, the
  注文入力（テーブル） tile, and the JA date line.
- **I18N-03** JA persists across admin pages in the session:
  `/admin/items` shows the JA sidebar chrome (its body may
  stay English — W11's scope, asserted as chrome-only).
- **I18N-04** `POST /admin/lang` `lang=en` restores the EN
  shell.
- **I18N-05** Bogus value (`lang=fr`) falls back: EN shell,
  no 500, and `staff.lang` unchanged-or-en (never the bogus
  value in the DB).
- **I18N-06** Preference survives logout/login: set JA,
  log out, log in again — the dashboard is JA without
  touching the switcher; `staff.lang = 'ja'` in the DB.
- **I18N-07** A stored `en` preference (set in the DB)
  applies at login: fresh login renders EN.
- **I18N-08** Customer surface unaffected and no cross-talk:
  in one browser jar, set the customer language to EN via
  `POST /lang`; the customer landing renders EN; switch the
  STAFF language to JA; the customer landing still renders
  EN (its own key), and the staff shell is JA.
- **I18N-09** Missing-key fallback is pinned at unit level
  (`cargo test`: `pick` with an empty JA entry returns EN;
  `Locale::parse` of garbage returns En) — stated here so
  the HTTP suite need not fake a missing translation.
- **I18N-10** Signed-out switcher: on the login page, POST
  `lang=ja` → the login page renders ログイン; logging in
  then lands on the JA dashboard (the session choice wins
  over the stored preference) and persists to `staff.lang`.
- **I18N-11** Phone-width layout: Playwright screenshots of
  the home page in EN and JA and one admin page (items) in
  JA at 390 px — `document.scrollWidth <= 390` in each (no
  horizontal overflow), filed under
  `~/workspace/restaurant-platform-programme/w3-i18n/`.

- **I18N-12** Bill change label: a settled bill with change, read back under a Japanese staff UI, labels the change block with the catalogue's word and never the English string (regression pin for the shift-simulation defect D-02).
## 8. Non-goals / boundaries

- No route, gate, or money-path change; the only new route
  is `POST /admin/lang`. No behaviour change beyond language.
- Customer surface: zero changes (code, keys, defaults).
- Printed receipts stay Japanese (standing rule, R5).
- The styled staff error page stands alone and stays as-is
  (W11 may catalogue it with the sweep).
- Suite hooks that scrape the shell keep working because the
  default is English; any hook broken by the shell markup
  itself (not language) is updated at equal strength.
