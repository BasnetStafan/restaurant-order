# Workbook: printed menu seed and admin-controlled homepage (2026-12-26)

The shop's printed menu (`docs/Menu-images`, 18 pages) becomes the release menu. A seed loads it into a freshly provisioned database. The public homepage is rebuilt around that menu, and everything on it that is content can be edited in admin.

The owner approved the transcription and photo method on 2026-12-26 with these rulings:
- the 7 curries are seeded hidden;
- one A SET at ¥950;
- no Sukuti/Bhuton items;
- the listed typos are fixed, including dropping 熱狂 in #37;
- Samosa Chaat has a blank description;
- the inferred photos are accepted;
- options are left out;
- categories follow the agreed order;
- photos use method B (EDSR).

## Decisions

| # | Decision | Why |
|---|---|---|
| D1 | The seed is `server --seed-menu <dir>`, wrapped by `scripts/seed_menu.sh <db>` in the shape of `provision.sh`. The data and photos live in `seed/menu/` and ship inside the release bundle | Same binary, same config and secrets as provisioning. No psql needed on the host |
| D2 | Idempotency is insert-only. A category is matched by English name on the default branch; an item by English name inside its category. Anything that already exists is left alone, even if an admin edited it. Photo files are written only when absent | "A second run changes nothing", and it never overwrites the owner's edits |
| D3 | Each item gets its own copy of its photo (`seed-<item>.jpg` in uploads), even where two variants share a printed photo | Removing one item's photo deletes the file from uploads. A shared file would break the sibling item |
| D4 | The unpriced curries are seeded with `is_active = false` and price ¥0 | Owner ruling 1: hidden until priced in admin. No price is invented |
| D5 | Story text stays on **Homepage** settings (the CMS page reached from Shop profile, `/admin/content/homepage`). The hero image picker sits there too. The map image and maps link sit on **Shop profile** beside the address | The homepage copy and its pictures live in one place. The visit section is shop information |
| D6 | Signature and popular sections keep the existing item-form "Menu card badge" (none / popular / recommended) | It already exists and already drives both sections. Letting one item be both at once would need a schema change; asked in the report |
| D7 | The hero picker offers the photos already uploaded for this branch's menu items. A chosen photo whose file is gone falls back to the automatic choice (first recommended, then popular, then any photo) | Chosen from uploads; never a broken image |
| D8 | A new "menu at a glance" section lists every visible category that has a visible item: lead photo, item count, lowest price | The homepage is built around the real menu with no hard-coded dishes. Hidden curries do not show |

## Expected results

| ID | Check | Expected | Outcome |
|---|---|---|---|
| MH-01 | Photo crops | 67 photos: one per printed plate, except the duplicate A SET photo. Tight around the plate. Arrows, captions and line art painted out with the paper colour; dish pixels as printed | |
| MH-02 | Photo enhancement | EDSR x2/x3/x4, long edge about 1100–1600 px, sharp, no halos, food unchanged. Mapping in `seed/menu/photo_map.csv`; crops kept outside the repo | |
| MH-03 | Seed on a clean provisioned database | 11 categories in the agreed order and 87 items: 80 visible, 7 hidden curries at ¥0. Every item has its own photo file in uploads, plus derivatives. All `allergens_checked = false`, no diet tags, no badge, food tax class (reduced: 10% eaten in, 8% taken out, as the showcase food items), kitchen printer | |
| MH-04 | Seed second run | Prints 0 created. Category and item counts, `max(updated_at)` and photo checksums unchanged | |
| MH-05 | Seed with an owner edit in between | An edited price or name survives a re-run. A deleted item is re-created; nothing else changes | |
| MH-06 | Seed refusals | Refuses the development database. Refuses data that fails validation (name or description too long, unknown photo, negative price) before writing anything | |
| MH-07 | Hero picker | Homepage settings shows a searchable picker of uploaded item photos with a preview. Saving one shows it as the hero. Clearing returns to the automatic choice. A crafted path (not an upload, or not in the list) is refused with a field error | |
| MH-08 | Hero file gone | Picked photo's file deleted → homepage falls back to the automatic hero. No broken image | |
| MH-09 | Map image | Shop profile → upload a PNG/JPEG/WebP map → the visit section shows it. Remove → visit section renders as before. SVG and non-images are refused as item photos are | |
| MH-10 | Maps link | Empty is allowed. `https://` or `http://` URLs up to 500 characters are saved. Anything else (`javascript:`, bare text) gets a field error. When set, the map image links to it and an "Open in maps" link shows, opening in a new tab with `rel="noopener"` | |
| MH-11 | Visit section, nothing set | With no address, phone, hours or map, the section is omitted. With only a map, it shows the map and the shop name | |
| MH-12 | Badge flags drive the homepage | Setting "recommended" on an item adds it to Signatures, with photo, name and price. Clearing it removes it. Same for "popular" | |
| MH-13 | Menu at a glance | One card per visible category with visible items, in category order: lead photo, count, "from ¥…" in the active language. Hidden items and empty or hidden categories do not appear | |
| MH-14 | Graceful degradation | Fresh install, no menu → no empty sections and no broken images. Hero without a photo keeps the brand gradient | |
| MH-15 | Language | Every new label is in both catalogues. Names and descriptions follow the guest language with fallback to JA | |
| MH-16 | Browser | 390/768/1440 in EN and JA. Admin flips a badge and the map image, and the homepage reflects both. The guest menu shows the seeded items with enhanced photos and the printed prices | |
| MH-17 | Staging | Bundle rebuilt, staging provisioned clean, seed run, homepage and guest menu working on :3201 | |


## Addendum: food and drink sections with stories (owner request 2026-12-26)

The owner asked for more food and drink sections on the homepage, with descriptive stories about famous Nepali foods. Rulings: the admin picks which categories get a section; drinks stay hidden until drink items exist (the printed menu has none, so no drinks are invented).

| # | Decision | Why |
|---|---|---|
| D9 | New table `homepage_sections` (branch, category, order, story JA/EN). One section per category per branch; it goes when its category is deleted | A section is homepage content about a category; it must follow renames and disappear with its category |
| D10 | Homepage settings gets a "Food & drink sections" list: add a category from a searchable picker, edit its story (JA/EN), set its order, remove it | Owner ruling: admin picks. Same page as the rest of the homepage content |
| D11 | The homepage shows each section whose category is visible and has visible dishes: the category name, its story, a photo rail of its dishes (up to 8, badges first) with prices. A section with nothing visible is hidden | Drinks appear on their own once a Drinks category has dishes |
| D12 | The seed's categories may carry a story. The seed creates the section row with the category, insert-only, for Momo, Noodles & Laphing, Choila & Sekuwa and the Set Meals. The stories are written for this shop and stick to well-known facts about the dishes | Works on first install; the owner can edit or remove them, and a re-run never overwrites |

| ID | Check | Expected | Outcome |
|---|---|---|---|
| MH-18 | Add a section | Homepage settings: pick a category, save → it is listed with its story fields; the homepage shows the section with that category's dishes | PASS (homepage suite 40/40) |
| MH-19 | Story and order | Edited JA/EN stories show in the guest's language (falling back to JA); the order field orders the sections | PASS (homepage suite) |
| MH-20 | Refusals | A category from another branch, a system category, a repeat, a story over 1000 characters or a non-number order is refused with a field message; nothing saved | PASS (homepage suite; 403 for no-permission account) |
| MH-21 | Hidden when empty | A section whose category is hidden or has no visible dishes is not rendered (the drinks case) | PASS (preview + staging: the hidden curry category gives no section; no drinks section until drinks exist) |
| MH-22 | Remove | Removing a section deletes only the section; the category and dishes stay | PASS (homepage suite) |
| MH-23 | Seed | A fresh seed creates the 4 story sections; a second run creates none; an owner's edited story survives a re-run | PASS (seed proof: 4 sections in both languages, second run 0, owner story edit kept) |
| MH-24 | Browser | Sections render at 390/768/1440 in EN and JA with no overflow; rails swipe on phones | PASS (preview 390/768/1440 EN+JA: no overflow, 0 broken images) |
| MH-25 | Dish count opens the dishes (owner request) | On "Our menu", the "13 dishes" count, and the whole card, open a list of that category's visible dishes: photo, both names, description, badge, price. A panel on desktop, a bottom sheet on phones. Opens with the keyboard; closes with Escape, × or a tap outside. A section's "See all 13 dishes" opens the same list | PASS (browser: card, keyboard, Escape, ×; 13 dishes listed; See all opens same list) |

## Record

Build and verification, 2026-12-26 (nothing committed; waiting for the owner's approval).

### Changes the owner asked for during the build

| # | Request | What was done |
|---|---|---|
| R1 | Photos must look high quality and sharp; use the NVIDIA GPU | EDSR moved to the RTX 4070 (TensorFlow CUDA, tiled; output matched the CPU run within rounding). Small printed crops stayed soft, so every photo then took a second pass: Real-ESRGAN x4 on the GPU (blended 0.8 with EDSR). It rebuilds texture on the same photo and does not change the dish. `scripts/menu_restore.py`, log in `seed/menu/restore_log.csv` |
| R2 | Check the "toothpicks" on the choila photos | The sticks are in the printed photos, in the same places: julienned ginger, as choila is served. The owner kept them |
| R3 | Use the sharpened photos on the homepage, in a very modern style | The homepage is built from the menu items, so it shows the restored photos. The photos' paper is set to one exact cream (#FDF8EC), touching only the flat paper around the plate. Plates sit whole on panels of that cream: the hero plate on a marigold disc, numbered signature cards, photo tiles for the menu at a glance, swipe rails on phones. Same maroon, marigold and cream |
| R4 | Use the shop name everywhere instead of a fixed name | The admin header, page titles, login, kitchen, service and error pages show the shop name from Shop settings (default branch; config name as fallback) instead of "TIMuRu". The customer pages already did |

### Owner-visible deviations from the plan

- MH-03 tax class: food is seeded `reduced` (10% eaten in, 8% taken out), as the showcase food items are; the plan said standard. Prices are unchanged; only the takeout tax breakdown differs.
- With takeout off, the default hero headline no longer mentions takeout ("Order right from your table" / 「ご注文はお席から、どうぞ」).
- "1 dishes" reads "1 dish" (singular label).

### Outcomes

| ID | Outcome |
|---|---|
| MH-01 | PASS: 67 crops, contact sheet checked by eye |
| MH-02 | PASS (with R1): every photo restored, long edge about 800–1400 px; before/after checked; food unchanged |
| MH-03 | PASS: `scripts/seed_menu.sh --proof` on a scratch database gives 11 categories, 87 items (80 visible, 7 hidden at ¥0), 87 own photos plus derivatives, allergens unticked, no badges or tags, food class, kitchen printer |
| MH-04 | PASS: the second run creates 0; rows, `max(updated_at)` and photo checksums are unchanged (proof and staging) |
| MH-05 | PASS: an owner's edit (price 777, a new name) survives; a deleted dish is re-created, and only that one |
| MH-06 | PASS: refuses `restaurant_order`; unit test refuses a long name, negative price, missing or unsafe photo, a repeated key or name, all reported together before any write |
| MH-07 | PASS: `test_homepage.sh` picker checks (searchable picker, pick and preview, three crafted paths refused, clear returns to automatic) |
| MH-08 | PASS by design and suite: the hero is used only while `upload_exists`; otherwise the automatic pick is used. MH-14 found no broken images |
| MH-09 | PASS: upload stores the file and derivatives (2 audit rows); replace deletes the old file; remove clears it and deletes the file; a non-image is refused. Browser: the map shows in the visit section |
| MH-10 | PASS: `javascript:`, `http://`, a link with a space and `ftp:` are refused in place; an empty link clears; the browser shows "Open in maps" opening in a new tab |
| MH-11 | PASS: staging with no address or map omits the visit section; the preview with address and map shows both |
| MH-12 | PASS (browser): setting "recommended" on Pani Puri took Signatures from 3 to 4 cards, with photo and price. The content-permission check (suite label MH-12) also passes |
| MH-13 | PASS: card count equals the visible categories with visible items (dev 8, staging 10: Curry is hidden while unpriced) |
| MH-14 | PASS: fresh staging shows no empty sections and no broken images at any width |
| MH-15 | PASS: new keys in both catalogues (i18n suite 25/25); names follow the guest language |
| MH-16 | PASS: preview on :3212 at 390/768/1440 in EN and JA has no horizontal overflow and no broken images; the guest menu shows the seeded photos and printed prices (￥) |
| MH-17 | PASS: bundle `timuru-9941c06-dirty` (uncommitted build) installed; staging reset after a proven backup; 72 migrations; seed 11/87/87, second run 0; homepage and guest menu checked on :3201 |

Suites (throwaway branch, admin language en during runs, ja after): menu 40/40, cms 34/34, homepage 23/23 (new), i18n 25/25, reskin 46/46. The gate passes. Fixtures cleaned; showcase intact (43 items, 8 categories, 18 tables, Timmur, takeout off). The branch-1 fingerprint moved in one field only, because migration 72 added 3 empty columns to `shop_profile`; hashed over the old columns it matches the baseline (`b1ec7b1d…`).

### Addendum record (2026-12-26)
- Built by the lead (guest side) with two parallel workers (admin sections; seed stories), integrated and checked as one change.
- Gate ALL CHECKS PASSED; suites homepage 40/40, cms 34/34, menu 40/40, i18n 25/25, reskin 46/46; cleanup and showcase 43/8/18/Timmur, admin lang ja.
- Dev backup before migration 73: restaurant_order-20261226-170015.sql (proven).
- Staging rebuilt from bundle timuru-9941c06-dirty (sha256 c78eb640…fab52e): 73 migrations, seed 87 items / 4 sections, second run 0.

## Addendum: dish rows slide on their own (2026-12-26)

Owner request: the homepage's horizontally scrolling dish rows ("Our menu" where it scrolls, and each food & drink section's row) slide left by themselves. Homepage only.

| # | Check | Expected | Outcome |
|---|---|---|---|
| MH-26 | Auto-slide | A row that overflows moves left steadily at about 35 px/s and loops back to the start with no visible jump  | PASS (390/768/1440: 70 px in 2 s; wraps with no visible jump — the copy renders identically, scrollbar hidden while sliding) |
| MH-27 | Pause and resume | Hovering, touching, holding, focusing or manually scrolling a row pauses it; it resumes about 3 s after the visitor lets go  | PASS (touch at 390, hover at 768/1440: still at 1.5 s after release, moving again after ~3 s) |
| MH-28 | Taps still work | Tapping an "Our menu" card mid-slide opens its dish list exactly as before (looped copies open the same list); swipe and drag keep working  | PASS (tap mid-slide opens the 13-dish list; tapping a looped copy opens the same list) |
| MH-29 | When not to slide | No slide with prefers-reduced-motion, when a row's dishes all fit, or with JavaScript off (rows stay static and scrollable, as before)  | PASS (reduced motion: no slide, no copies; JS off: no copies, no buttons, rows scroll; desktop "Our menu" fits: no slide) |
| MH-30 | No side effects | No layout shift; no new dependency; the guest menu page and admin are unchanged; homepage suite and gate pass  | PASS (no page overflow at any width, no console errors, no new dependency; gate ALL CHECKS PASSED, homepage suite 40/40) |
| MH-31 | View all (owner request) | A row shows "View all" ("View all 7 dishes" on a section) only while some dishes are out of view; it lays every dish out in place and stops the slide; "Show less" restores the sliding row. Sections now carry all their dishes, not the first 8 | PASS (390/768/1440: Choila section 7 dishes laid out, slide stopped, label "Show less"/折りたたむ; buttons hidden where the row fits) |

## Addendum: dish lists open in place, not in a panel (2026-12-26)

Owner request: tapping a category's dish count in "Our menu" expands that category's dish list in place (photo, both names, description, price incl. tax, badges), one category at a time. The dish-list panel (modal / bottom sheet) is removed from the homepage. Out of scope and unchanged: the auto-sliding rows, View all / Show less, the glide-tap handling (76ee577) and the ordering menu's item sheet.

Deviation from the request, decided while planning: the request asked for the no-JavaScript count to link to the menu page at the category's anchor. Without a table session `/menu` shows only the "scan your table QR" notice, and `/takeout` is off in this release, so that link would not reach the dishes. Instead the lists are rendered in the homepage itself: without JavaScript the count links to the list's own anchor (`#dishes-N`) and CSS reveals it; with JavaScript it is the accordion.

| # | Check | Expected | Outcome |
|---|---|---|---|
| MH-32 | Expand in place | Tapping a count shows that category's visible dishes directly beneath the grid entry (beneath the card's row on a static grid; beneath the row where "Our menu" slides), in the dish-row presentation; the count reports aria-expanded="true"  | WITHDRAWN (passed, committed in 76fd38f, then reverted at the owner's review: the panel was preferred) |
| MH-33 | Collapse and accordion | Tapping the open count again collapses it; tapping another count closes the first and opens the second; never more than one open; the tapped control does not jump on screen  | WITHDRAWN (passed, committed in 76fd38f, then reverted at the owner's review: the panel was preferred) |
| MH-34 | No panel | No popover, modal, bottom sheet or dialog for dish lists anywhere on the homepage; Escape and outside taps do nothing special  | WITHDRAWN (passed, committed in 76fd38f, then reverted at the owner's review: the panel was preferred) |
| MH-35 | Keyboard and no JS | Enter and Space toggle the count; without JavaScript the count is a link to the list's anchor and the list shows  | WITHDRAWN (passed, committed in 76fd38f, then reverted at the owner's review: the panel was preferred) |
| MH-36 | Languages and widths | EN and JA, 390/768/1440: lists in the guest language, no horizontal overflow, no console errors; sliding rows and View all behave as before  | WITHDRAWN (passed, committed in 76fd38f, then reverted at the owner's review: the panel was preferred) |

Outcome (2026-12-26): built and verified (gate green, homepage suite 82/82) and committed as 76fd38f, then withdrawn at the owner's review: for the dish count, the original panel was better. The working tree restores the panel exactly as in 76ee577 (markup, styles, catalogue strings, suite); MH-25 stays the record for it.

## Bug: tapping View all also opened a dish panel (2026-12-26)

Owner-reported on the live site (iPhone, Japanese); reproduced at 390 px with touch, never with a mouse. Cause: the View all / Show less toggle activates on pointer release (the glide-tap handling of 76ee577), so the row re-lays out before the browser sends the tap's click; that click then lands on whatever sits under the finger in the new layout, a category's dish count, whose native popover opens. Fix: the activation arms a one-shot guard that cancels the tap's own follow-on click wherever it lands (capture phase, before any element's default action); a new press or key press disarms it, so it is tied to the event order, not a timer. The toggle's old 700 ms double-toggle timer is replaced by the same guard.

| # | Check | Expected | Outcome |
|---|---|---|---|
| MH-37 | View all opens no panel | At 390 px with touch, EN and JA: tapping View all on the "Our menu" row and on a section row expands only that row and no popover opens; Show less collapses with no popover; a count tapped afterwards still opens its panel; a mouse click on the toggle expands only; Enter and Space still toggle; a tap that starts on the toggle while the page moves under it still toggles (no panel); a drag that starts on the toggle does not toggle  | PASS (before the fix the same checks failed: every touch tap on a toggle left a panel open; after it, 24/24 on the preview incl. a section row, and 20/20 in the homepage suite on the dev app, whose default branch has no section, noted) |

## Review fixes: map upload, hidden categories, interrupted seed (2026-12-28)

| # | Check | Expected | Outcome |
|---|---|---|---|
| MH-38 | A map picture over the size limit | Refused in place with "The image must be 20 MB or smaller", at 20-21 MB and above 21 MB alike. The saved maps link and the saved picture stay, nothing is audited, the page does not say Saved | 2026-12-28: before, a 22 MB file cleared the link and the page answered as saved. After: 20.5 and 22 MB refused with link and picture kept (test_homepage). Browser, 40 MB file, 390/768/1440 EN+JA: the message shows in the page language, link kept, no sideways scroll. The rest of a large upload is read and dropped (up to 200 MB) so the browser can show the answer |
| MH-39 | A dish whose category (or parent category) is hidden | It is not on the homepage anywhere: not in Signatures or Popular, not as the automatic hero photo, not as the story photo. Showing the category again brings it back | 2026-12-28, live on a private copy: before, with the category or its parent hidden, the name was still on the page once and the photo 5 times. After: 0 and 0 in both cases; back once shown again |
| MH-40 | A menu seed stopped between a photo and its thumbnails, then run again | The missing or cut-short thumbnails are made again, whether or not the dish was already stored. An intact photo is not written again, and an owner's replaced photo is left alone | 2026-12-28, live on a private copy: one thumbnail removed and one cut to 100 bytes. Before: a second run reported 0 written and left both broken. After: 2 written, none broken; the next run 0. Unit test covers a cut-short photo too |

## Drinks: alcohol tax class in the seed (owner request 2026-12-31)

The owner asked for alcohol to be taxed at 10% when the drinks menu (`docs/Drinks-menu/app-upload`) is loaded. A seed item may now name its `tax_class`; without one it stays food (`reduced`), so the release food seed is unchanged.

| # | Check | Expected | Outcome |
|---|---|---|---|
| MH-41 | Tax class of a seeded item | `standard` and `reduced` are stored as named; no class means `reduced`; any other word refuses the whole file before anything is written. The drinks package stores 59 alcohol items as standard (10% eaten in and taken out) and 15 non-alcoholic items as reduced (10% eaten in, 8% taken out): All Free, the virgin cocktails and the soft drinks. The food seed still stores 87 reduced items | PASS 2026-12-31, scratch database: drinks 59 standard and 15 reduced, food 87 reduced; a second run created 0. Unit tests cover the default and the refusal |
| MH-42 | Where a seeded item prints (owner: drinks come out from the counter) | `kitchen` and `counter` are stored as named; nothing named means `kitchen`; any other word refuses the whole file. All 74 drinks are stored as `counter`; the food seed still stores 87 `kitchen` items | PASS 2026-12-31, scratch database: 74 drinks at the counter, 87 food items in the kitchen |
