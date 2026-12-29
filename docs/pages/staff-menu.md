# Staff pages — Menu management (S-16 … S-24)

Part of the [page specification](README.md). Product rules:
spec §5.1, §5.4, §6.3, §7.9. Permission for every page:
`menu`. Everything is scoped to the **working branch**,
except the option registry, which is global.

Common form rules:
- Each form has a form ticket. Saving a stale copy (someone
  else saved since you opened it) is refused and nothing is
  overwritten. What was typed stays in the form, with the
  value saved now under each field that differs; saving
  again applies it on purpose. A person's own photo upload
  or stock change does not make their open form stale.
- A typed number that cannot be read (`abc`, `12.5`, a
  negative price) is refused beside its field; `１０００` and
  `1,000` are read as 1000.
- Leaving with changes shows "Unsaved changes".
- Errors appear beside their fields.

---

## S-16 Categories — `/admin/categories`

Template `categories.html` + `parts/categories_bulk.html`.

```
1440
┌────────┬──────────────────────────────────────────────────────────────────┐
│sidebar │ Categories                                     [+ New category]  │
│        │ Order Name        English    Short  Code  Colour  Visible        │
│        │ [1 ]  カレー       Curries    [カレ] [C1]  ● ▾     ☑  Full edit │ Delete │
│        │ [2 ]   └ 野菜     Veg        …                    ☑  Full edit │ Delete │
│        │ [3 ]  ドリンク     Drinks     …              ⏱    ☑  Full edit │ Delete │
│        │ [99]  未設定       Uncategorised (system)        ☑  —            │
│        │ [+ Add row]                                     [Save all]       │
│        │ Deleting a category moves its items to "Uncategorised".          │
└────────┴──────────────────────────────────────────────────────────────────┘
390: one card per category with the same inline fields.
```

| Element | Rule |
|---|---|
| Rows | Top-level categories with their subcategories indented below. ⏱ marks a category with an availability window |
| Inline fields | Order, Japanese name, English name, short name, code, colour (12-colour palette or Auto), visible |
| System row | "Uncategorised": its name and order are editable; there is no Delete |
| Add row | Adds a blank row; it is created on Save all |
| Save all | Saves the changed rows in one transaction; any invalid row → nothing saved, the errors are listed by row and everything typed stays. A row someone else changed since the sheet was opened is refused the same way, naming the row and what is saved now; rows not touched here never overwrite another person's change. Saving again applies it |
| Delete | Confirm → the row is marked "Will be deleted when you save all", with **Undo**. On Save all, items move to Uncategorised and subcategories become top level; audited |
| Full edit | → S-17 |
| Export | CSV export (link on S-23) |

| ID | Check |
|---|---|
| S16-A1 | Deleting a category with 3 items moves them to Uncategorised; no item is deleted |
| S16-A2 | The system category has no Delete; a crafted delete is refused |
| S16-A3 | A Save all with one blank Japanese name saves nothing and names the row |
| S16-A4 | Two people change different rows of the same sheet: both changes stand. The same row: the second save is refused and names it |

---

## S-17 Category edit — `/admin/categories/new`, `/admin/categories/{id}/edit`

Template `category_edit.html` + `parts/category_form.html`.

| Section | Field | Rule |
|---|---|---|
| Basics | Japanese name | Required, ≤ 100 |
| | English name | Optional |
| | Short name | Optional; shown on the register and the home menu instead of the name |
| | Code | Optional |
| | Parent | None, or a **top-level** category (combobox). A category that has children cannot get a parent |
| Display | Display order | Integer |
| | Colour | Palette swatch or Auto |
| | Active | Checkbox; inactive hides the category and its items from customers |
| Availability | From / To date · Weekdays · Start / End time | All optional. Start later than End means an overnight window. Hint: "Leave blank to always show" |

| ID | Check |
|---|---|
| S17-A1 | Choosing a subcategory as the parent is refused |
| S17-A2 | Window Fri–Sat 22:00–02:00 shows on Saturday at 01:00 |

---

## S-18 Items — `/admin/items`

Template `items.html` + `parts/items_rows.html` +
`parts/item_row.html`.

```
1440
┌────────┬──────────────────────────────────────────────────────────────────────┐
│sidebar │ Items     43 active · 9 categories · 2 sold out · 6 option groups    │
│        │ [+ New item] [Bulk & CSV] [Photos]                                   │
│        │ [ 🔍 name / code / barcode ] [Category 🔍▾] [Stock: all ▾] [Filter]  │
│        │ Photo Name         Category Price  Tax  Printer Stock  Status        │
│        │ [img] Butter ch.   Curries  ¥1,200 ※8% Kitchen  12 ▾   On sale [Mark sold out] │
│        │ [img] Keema        Curries  ¥1,100 ※8% Kitchen  0  ⚠   Sold out [Back on sale] │
│        │ Stock ▾ → (•)Add ( )Subtract ( )Set ( )Waste ( )Stop tracking  Qty [ ] Reason [ ] [Adjust]
│        │ ‹ Prev  1/3  Next ›                                                  │
│        │ Quick register                                                       │
│        │ Name [____] Category [▾] Price [____] Tax class [▾]  (× 5 rows) [Register] │
└────────┴──────────────────────────────────────────────────────────────────────┘
390: one card per item (photo, name, price, status toggle; stock collapsed).
```

| Element | Rule |
|---|---|
| Stats | Active items · categories · sold out · option groups |
| Filters | Search (name, English name, code, barcode) · category (combobox) · stock (all / tracked / untracked / low / out) · paginated, with the filters kept |
| Row | Photo · name (+ ⏱ when scheduled) · category · price · tax class (after DV-2: "Reduced" / "Standard") · printer station · stock (number, ⚠ when low, "—" when not tracked) · status |
| Sold-out toggle | **Mark sold out** / **Back on sale**; instant; audited |
| Stock adjust | Add / Subtract / Set / Waste (quantity ≥ 0, reason required) / Stop tracking. Writes a stock movement (spec §6.3). A refusal is shown on that item, with the quantity and reason kept |
| Quick register | Several rows of name, category, price and tax class → creates active items with defaults (kitchen station, no image). Any wrong row → nothing is registered, every row stays filled in and the wrong one carries its message |

| ID | Check |
|---|---|
| S18-A1 | Searching a barcode finds its item |
| S18-A2 | Waste 2 without a reason is refused; with a reason, stock −2 and a `waste` movement |
| S18-A3 | Set to 0 shows the item as sold out on the customer menu |
| S18-A4 | Stop tracking clears the count; the item no longer blocks orders |

**Sold-outs list 🟢 (UX-M6, Wave 2).** Its own page, `/admin/items/sold-outs`, laid out as a sheet: it works without JavaScript and a save is a plain post.

```
[ Sold-outs ]   ← button beside [+ New item]; opens /admin/items/sold-outs
┌ Sold-outs ──────────────────────────────────┐
│ 🔍 [ filter by name ]                        │
│ CURRIES                                      │
│ ☑ Keema curry            (sold out)          │
│ ☐ Butter chicken                             │
│ NAAN …                                       │
│          [ Cancel ]  [ Save (changes: 2) ]   │
└──────────────────────────────────────────────┘
```

| Rule | Detail |
|---|---|
| List | Every **active** item of the branch, grouped by category in menu order, ticked when sold out now. A name filter above it. Rows ≥ 44px |
| Save | One request sets `is_sold_out` for exactly the items whose tick changed, in one transaction; each change is audited like the single toggle (`menu_item.sold_out`, detail "sold out" / "back on sale"). The button reads "Save (changes: {n})" and is disabled at 0 |
| Stock | A tracked item at stock 0 shows ticked and **locked** with "Out of stock — adjust stock" (its sold-out comes from stock, not the flag). Unticking never changes stock |
| Stale | The form carries each item's state as loaded; a change saved elsewhere meanwhile is refused for that item with "Changed by someone else — reopen the list" and nothing is saved (one transaction) |
| Permission | `menu`, as the single toggle |
| Home "Open" step | The same list is reused by the Open-the-day checklist when UX-M2 (Wave 4) is built; not part of Wave 2 |

| Element | EN | JA |
|---|---|---|
| Button / sheet title (UQ2-5 (a): "today" dropped) | Sold-outs | 品切れ |
| Save | Save (changes: {n}); "Save" before any change | 保存（{n}件）／保存 |
| Locked row | Out of stock — adjust stock | 在庫切れ — 在庫を調整 |
| Result toast | Changes saved: {n} | {n}件を更新しました |
| Stale | Changed by someone else — reopen the list | ほかの端末で変更されました — 開き直してください |

| ID | Check |
|---|---|
| S18-A5 🟢 | Tick two items and untick one sold-out item, Save → exactly three changes, three audit rows, the customer menu shows the two sold out |
| S18-A6 🟢 | A tracked item at stock 0 is ticked and cannot be unticked in the list |
| S18-A7 🟢 | A stale list (an item toggled elsewhere after opening) saves nothing and shows the stale message |

---

## S-19 Item edit — `/admin/items/new`, `/admin/items/{id}/edit`

Template `item_edit.html` + `parts/item_form.html` +
`parts/item_image_block.html` + `parts/item_stock_block.html`.

| Section | Field | Rule |
|---|---|---|
| Basics | Japanese name | Required |
| | English name | Optional |
| | Category | Required (combobox), from the working branch |
| | Japanese / English description | Optional |
| | Code, barcode | Optional; searchable |
| Price and printing | Price (yen, tax included) | Integer ≥ 0 |
| | **Tax class** | Standard (10%) or Reduced-eligible (8% takeout / 10% eat-in) (DV-2; replaces "Tax rate") |
| | Printer station | Kitchen or Counter |
| | Cost price | Optional, ≥ 0; staff-only, never used in money totals |
| Display | Display order · Highlight (none / Popular / Recommended) · Active · Sold out | |
| Stock | Initial stock (empty = not tracked) · Low-stock threshold | On create; on edit, stock moves only through the adjust block |
| Availability | Same as S-17 | |
| Image | Upload (PNG, JPEG or WebP, ≤ 20 MB and ≤ 64 megapixels) → resized, upright copies; a picture whose copies cannot be made is refused, never "Saved"; an upload does not disturb what is typed in the form above; Remove | |
| Options | Link to S-20 | |
| Allergens and dietary 🟤 | Ten ticks in two groups: **Allergens** (the 8, fixed order) and **Dietary** (Vegetarian, Spicy), labels from the catalogue with their icons. UQ5-6: an "I have checked this item's allergens" tick, required to save any allergen state; until ticked once, guests see "ask staff". A change is audited (`menu_item.tags`, detail lists the codes added and removed) | Fieldset with legend; each tick ≥ 44px |

| ID | Check |
|---|---|
| S19-A1 | A 25 MB image is refused with a size message; a PNG is accepted and shows its thumbnail |
| S19-A2 | Changing the price does not change any placed order (M3) |
| S19-A3 | An item cannot be moved to another branch's category |
| S19-A4 🟤 | Ticking Wheat and Spicy and saving shows both on the guest card at once; a crafted code outside the fixed ten is refused and nothing is saved |
| S19-A5 🟤 | Changing the tags never changes a placed order (M3; the slip's and the KDS allergen row read the snapshot, UQ5-2) |

If Wave 4's UX-M5 has split the form into Basics and
Advanced, the tags section sits in **Basics**: it is guest
safety information, not an advanced setting.

---

**Wave 4 🟠 (UX-M5, W4-R6, UQ4-4).** Basics open (category, names, descriptions, price, tax class, active, sold out, then the allergen and dietary tags); Advanced folded (code, barcode, cost, printer station, highlight, display order, availability, stock), opening itself on an error inside. At ≥ 1180px the guest card previews in Japanese and English side by side as you type. Quick register unchanged. Workbook W4-28…30.

## S-20 Item options — `/admin/items/{id}/options`

Template `item_options.html` + `parts/item_options_body.html`.

| Element | Rule |
|---|---|
| Attached groups | Group, English name, selection (Single / Multi, min–max), values, display order, **Required on this item**, **Detach** |
| Attach | Pick a registered group (combobox) → Attach. A group already attached is refused |
| Save order | Saves the display order |

| ID | Check |
|---|---|
| S20-A1 | Marking a group optional on this item gives customers a "None" choice |
| S20-A2 | Attaching the same group twice is refused |

---

## S-21 Option registry — `/admin/options`

Template `options.html` + `parts/options_rows.html`. The
registry is global (shared by every branch).

Columns: Group · English name · Selection · Values ·
Attached to (item count) · Updated (JST) · Edit. A search
box filters the list; **+ New option group**. Empty: "No
option groups match."

---

## S-22 Option edit — `/admin/options/new`, `/admin/options/{id}/edit`

Template `option_edit.html` + `parts/option_form.html` +
`parts/option_values.html`.

| Section | Field | Rule |
|---|---|---|
| Group | Japanese name (required) · English name | |
| Selection | Single or Multi; min and max picks (Multi) | 0 ≤ min ≤ max; max ≤ number of values |
| Values | Japanese name (required) · English name · price change (signed yen) · display order · on offer | Add value / Save (each value is edited in its row) / Delete value. A value in an open cart cannot be deleted; its price can change, and carts holding it are priced as at sending. A value not on offer is no longer offered |
| Delete group | | Refused while attached: "This group is attached to {n} item(s). Detach it from every item before deleting it." |

| ID | Check |
|---|---|
| S22-A1 | A −¥100 value on a ¥80 item gives a ¥0 line, never negative |
| S22-A2 | Deleting an attached group is refused with the count |

---

## S-23 Bulk edit and CSV — `/admin/items/bulk`

Template `menu_bulk.html` + `parts/bulk_workspace.html` +
`parts/bulk_preview.html`.

| Step | Rule |
|---|---|
| 1. Choose | Scope (all items, or one category) · operation (change price / activate / deactivate) · price mode (fixed yen or percent) · amount (signed; percent −99 … 1000) |
| 2. Preview | A table of each item: Now → After, with the count. Percent rounds half-up to whole yen; a price never goes below ¥0 |
| 3. Apply | Confirm → all items in one transaction; audited with the count. If a price moved after the preview, or the dishes in the scope changed, nothing is changed and a fresh preview is shown |
| CSV | Export categories · Export items · Import (→ S-24) |

| ID | Check |
|---|---|
| S23-A1 | +10% on ¥1,155 previews ¥1,271 (half-up) |
| S23-A3 | A price changed elsewhere between preview and apply: nothing is applied, and the new preview shows the current prices |
| S23-A2 | A price change applies to exactly the previewed items; if one was added in between, nothing is changed and a fresh preview is shown |

---

## S-24 CSV import — `/admin/items/import`, `/admin/items/import/{id}`

Template `menu_import.html` + `menu_import_preview.html` +
`parts/import_preview_body.html`.

| Step | Rule |
|---|---|
| 1. Upload | Kind (categories or items) + a CSV file (UTF-8; a header row in the export's format). A file that is not text is refused with a message |
| 2. Validate | Every row is checked; the batch is stored |
| 3. Preview | Counts of new / updated rows; an error table (line, error). Any error → Apply is disabled |
| 4. Apply | Once only (a second apply is refused); only in the branch the batch was uploaded in |

Items CSV columns include `tax_class` (DV-2). A file with
the old `tax_rate` column is accepted: 8 → reduced,
10 → standard (SA-2-10).

| ID | Check |
|---|---|
| S24-A1 | A file with one bad price shows the line number and cannot be applied |
| S24-A2 | Applying the same batch twice is refused |
| S24-A3 | Exporting and re-importing the items without changes creates no new items and changes no values |
| S24-A4 🟤 | UQ5-8: the items CSV carries `tags` (codes joined with `;`, e.g. `wheat;milk;spicy`) and `allergens_checked` (`1`/`0`). An unknown code fails validation with its line number; a file without the columns leaves every item's tags unchanged; S24-A3 still holds |

**Deviations (area)**

| ID | Today |
|---|---|
| PD-19 | Section titles and field labels in the item, category and option forms, and the options pages, are hard-coded English (DV-16) |
| PD-20 | The item form and quick register still offer a "Tax rate" (8/10) instead of a tax class (DV-2). **Fixed 2026-12-06 with DV-2, awaiting review** |
