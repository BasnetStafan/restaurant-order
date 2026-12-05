# Customer pages — Home and info (C-01, C-02)

Part of the [page specification](README.md). Product rules:
spec §2.3, §7.11.

These pages use the plain customer layout
(`customer/layouts/base.html`): shop name, JA/EN toggle and
footer. Their branch is the default branch (or the takeout
branch in the phone session, once DV-5 lands).

---

## C-01 Home — `/`

Template `home.html`.

**Purpose.** The shop's public landing page. Dine-in guests
normally arrive by QR (C-03) and never see it; it serves
takeout guests and anyone who opens the shop's link.

```
┌──────────── 390 ────────────┐      ┌──────────────── 1440 ────────────────┐
│ TIMuRu             [JA|EN]  │      │ TIMuRu                      [JA|EN]  │
│ ┌─────────────────────────┐ │      │ ┌──────── hero (max 1080) ─────────┐ │
│ │      hero dish photo    │ │      │ │                                  │ │
│ └─────────────────────────┘ │      │ └──────────────────────────────────┘ │
│ TIMuRu                      │      │   TIMuRu · {shop name}               │
│ {shop name}                 │      │   Dine-in: scan the QR on your table │
│ Dine-in guests: scan the QR │      │   [ Order takeout ]                  │
│ code on your table.         │      │                                      │
│ [     Order takeout      ]  │      │   Phone · Address · Hours · Links    │
│ ─────────────────────────── │      └──────────────────────────────────────┘
│ ☎ 03-xxxx-xxxx              │
│ 📍 address                  │
│ 🕘 hours                    │
│ Access · Allergens (links)  │
└─────────────────────────────┘
```

| Block | Source / rule |
|---|---|
| Hero | The branch's recommended item's photo, else a popular item's, else any active item with a photo. With no photo at all, the designed medallion visual is shown. A lookup failure never breaks the page |
| Title | "TIMuRu" + the branch's shop name from its shop profile |
| Guidance | "To order in the restaurant, please scan the QR code at your table." (`landing_guidance`) |
| CTA | **Order takeout here** (`landing_takeout_cta`) → C-10 |
| Footer | Phone, address and hours (each only if set) + links to published info pages |

**Acceptance**

| ID | Check |
|---|---|
| C01-A1 | An empty profile field is omitted entirely, never shown as an empty label |
| C01-A2 | The EN toggle switches every string, including the guidance and the CTA |
| C01-A3 | With no item photos, the page shows the medallion and still renders |

---

## C-02 Info page — `/info/{slug}`

Template `info.html`.

**Purpose.** A published content page (access, allergen
policy, about us). Plain text only: paragraphs are split on
blank lines, with no HTML or markdown.

```
┌──────────── 390 ────────────┐
│ TIMuRu             [JA|EN]  │
│ Access                      │ ← page title (h1)
│ We are 3 minutes from …     │
│                             │
│ Parking is not available …  │
│ ─────────────────────────── │
│ footer                      │
└─────────────────────────────┘
```

| Rule | Detail |
|---|---|
| Language | The EN title and body when set and the session is EN; otherwise JA |
| Unpublished or unknown slug | 404 page: "That page could not be found." with a link to C-01 |
| Security | Text is escaped; links are not made clickable |

| ID | Check |
|---|---|
| C02-A1 | An unpublished page returns 404 |
| C02-A2 | `<script>` in a page body renders as text |
| C02-A3 | A page without an EN body falls back to JA in EN mode |
