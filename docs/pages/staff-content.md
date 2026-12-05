# Staff pages — Content (S-27 … S-29)

Part of the [page specification](README.md). Product rules:
spec §7.11, §8.6, §4.1. Permission: `content`. The shop
profile is **per branch** (the working branch). Notices and
pages are **global** (shared by all branches).

Customer-facing text entered here is plain text: it is
escaped when shown and never interpreted as HTML or
markdown.

---

## S-27 Shop profile — `/admin/content/shop`

Template `shop_settings.html` + `parts/shop_form.html`.

```
1440
┌────────┬──────────────────────────────────────────────────────┐
│sidebar │ Shop profile · Main                                   │
│        │ Shop information                                      │
│        │  Shop name*                     [TIMuRu            ]  │
│        │  Invoice registration number    [T1234567890123    ]  │
│        │  Business-day changeover time   [04:00]               │
│        │ Contact and hours                                     │
│        │  Phone                          [03-1234-5678      ]  │
│        │  Address                        [__________________]  │
│        │  Opening hours                  [11:00–22:00 (L.O.…]  │
│        │                                 [Save]                │
│        │ Branches →                                            │
└────────┴──────────────────────────────────────────────────────┘
```

| Field | Rule | Used by |
|---|---|---|
| Shop name | Required, ≤ 50 | Customer header, receipts, tickets |
| Invoice registration number | Blank, or `T` + 13 digits | Receipts (omitted when blank) |
| Business-day changeover time | HH:MM, default 00:00 | Every "today" (spec §4.1) |
| Phone | Optional, ≤ 30 | Customer footer, receipts |
| Address | Optional, ≤ 200 | Customer footer, receipts |
| Opening hours | Optional, ≤ 200; free text ("11:00–22:00 (last order 21:30), closed Tuesdays.") | Customer footer |

| Action | Result | Refusal |
|---|---|---|
| Save | Stored for the working branch; audited; the next receipt and page use it | Validation; a stale form |

> **Caution.** Changing the business-day time moves the
> boundary of every "today" from the next request on. It
> should be changed only after a Z-close. The page shows
> this warning beside the field.

| ID | Check |
|---|---|
| S27-A1 | `T123` is refused; `T1234567890123` is accepted and printed on the receipt |
| S27-A2 | Saving in branch 2 does not change branch 1's receipt |
| S27-A3 | With a 04:00 changeover, an order at 01:30 counts toward the previous date's report |

**Deviations.** PD-25: labels are hard-coded English
(DV-16). PD-26: there is no warning beside the business-day
field.

---

## S-28 Notices — `/admin/content/notices` (+ `/new`, `/{id}/edit`)

Templates `notices.html` + `parts/notices_list.html`;
`notice_edit.html` + `parts/notice_form.html`.

**List.** Order · Title · Body (first line) · Status
(Published / Draft) · Updated (JST) · Edit · Delete. Empty:
"No notices yet."

**Form**

| Section | Field | Rule |
|---|---|---|
| Japanese | Title | Optional, ≤ 100 |
| | Body | Required, ≤ 2,000 |
| English (optional) | Title · Body | Same limits; shown in EN mode when set, otherwise JA |
| Display | Display order | Ascending in the notice band |
| | Published | Only published notices reach customers |

| Action | Result |
|---|---|
| Save | Stored; audited |
| Delete | Confirm → removed; audited |

When no notice is published, the config one-liner
(`customer_notice`), if set, is the fallback.

| ID | Check |
|---|---|
| S28-A1 | A draft notice never shows on C-05 or C-10 |
| S28-A2 | The EN body shows in EN mode; with none set, the JA body shows |

---

## S-29 Info pages — `/admin/content/pages` (+ `/new`, `/{id}/edit`)

Templates `content_pages.html` + `parts/pages_list.html`;
`content_page_edit.html` + `parts/page_form.html`.

**List.** Title · Customer address (`/info/{slug}`) ·
Status · Updated (JST) · Edit · Delete. Empty: "No content
pages yet."

**Form**

| Section | Field | Rule |
|---|---|---|
| Address | Slug | Required; lowercase letters, digits and hyphens; 3–60 characters; no leading or trailing hyphen; unique |
| Japanese | Title (required, ≤ 80) · Body (optional, ≤ 10,000) | Paragraphs split on blank lines |
| English (optional) | Title · Body | Same limits |
| Display | Published | Unpublished → 404 for customers |

| ID | Check |
|---|---|
| S29-A1 | Slug `Access` is refused; `access` is accepted |
| S29-A2 | A duplicate slug is refused |
| S29-A3 | A published page appears in the customer footer links |

**Deviations**

| ID | Today |
|---|---|
| PD-27 | The slug check allows 1–50 characters while its error message says 3–60; the rule must be one (3–60, as the message states) |
| PD-28 | Labels are hard-coded English (DV-16) |
