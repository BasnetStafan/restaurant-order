---
name: TIMuRu
description: Marigold & Maroon — the restaurant ordering, kitchen and register design language
colors:
  maroon: "#7F1D2D"
  maroon-hover: "#8C2438"
  maroon-deep: "#5C1220"
  maroon-tint: "#F8E1DC"
  maroon-tint-ink: "#6B1424"
  cream-on-maroon: "#FFF7E8"
  marigold: "#E8A317"
  paper: "#FBF6EF"
  surface: "#FFFBF5"
  ink: "#2A1A1E"
  ink-soft: "#5F4750"
  muted: "#7A5F66"
  line: "#E7D5CC"
  line-strong: "#D8BBAE"
  field-border: "#9A8082"
  tint: "#F7EBE3"
  disabled: "#D8C4BC"
  danger: "#DC2626"
  danger-tint: "#FDE3E0"
  danger-ink: "#9B1C1C"
  success: "#1E7A34"
  success-tint: "#DDEEDD"
  success-ink: "#14532D"
  urgent: "#E63E12"
  chip-cooking: "#F6D27A"
  chip-cooking-ink: "#5F3B00"
  chip-ready: "#D9EAD3"
  chip-ready-ink: "#245C2E"
  chip-served: "#E8E0D8"
  chip-served-ink: "#5E554E"
  kds-page: "#1C1215"
  kds-rule: "#4A3439"
  kds-muted: "#D9C6BC"
  kds-late: "#FF7A66"
typography:
  display:
    fontFamily: "Fraunces, Hiragino Mincho ProN, Yu Mincho, Noto Serif JP, serif"
    fontWeight: 700
  headline:
    fontFamily: "Inter, Noto Sans JP, -apple-system, Segoe UI, Hiragino Kaku Gothic ProN, Yu Gothic UI, Meiryo, sans-serif"
    fontSize: "24px"
    fontWeight: 700
    letterSpacing: "-0.01em"
  title:
    fontFamily: "Inter, Noto Sans JP, -apple-system, Segoe UI, Hiragino Kaku Gothic ProN, Yu Gothic UI, Meiryo, sans-serif"
    fontSize: "18px"
    fontWeight: 600
    letterSpacing: "-0.01em"
  body:
    fontFamily: "Inter, Noto Sans JP, -apple-system, Segoe UI, Hiragino Kaku Gothic ProN, Yu Gothic UI, Meiryo, sans-serif"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.6
  label-mono:
    fontFamily: "ui-monospace, SF Mono, SFMono-Regular, Menlo, Consolas, monospace"
rounded:
  sm: "6px"
  md: "8px"
  lg: "12px"
  xl: "16px"
  pill: "999px"
components:
  button-primary-guest:
    backgroundColor: "{colors.maroon}"
    textColor: "{colors.cream-on-maroon}"
    rounded: "{rounded.pill}"
    padding: "0 22px"
  button-primary-staff:
    backgroundColor: "{colors.maroon}"
    textColor: "{colors.cream-on-maroon}"
    rounded: "{rounded.md}"
  button-primary-hover:
    backgroundColor: "{colors.maroon-hover}"
  button-primary-disabled:
    backgroundColor: "{colors.disabled}"
  button-secondary-staff:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
  card-guest:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.xl}"
  input-staff:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
  chip-placed:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
  chip-cooking:
    backgroundColor: "{colors.chip-cooking}"
    textColor: "{colors.chip-cooking-ink}"
  chip-ready:
    backgroundColor: "{colors.chip-ready}"
    textColor: "{colors.chip-ready-ink}"
  chip-served:
    backgroundColor: "{colors.chip-served}"
    textColor: "{colors.chip-served-ink}"
  chip-cancelled:
    textColor: "{colors.maroon}"
  badge-urgent:
    backgroundColor: "{colors.urgent}"
    textColor: "#FFFFFF"
---

# Design System: TIMuRu

<!-- Canonical token source: docs/themes/theme-marigold.css. The live values sit in
     views/assets/css/design.css (guest, .customer-body) and views/assets/css/admin.css
     (staff, .admin-body). Change the theme file first, then both stylesheets. -->

## Overview

**Creative North Star: "The Festival Table"**

TIMuRu is set like a table laid for a festival. The ground is deep maroon on warm
cream paper. Marigold appears the way a garland does: a single bright thread that
marks what is happening right now. The mood takes its character from Nepali festival
colour, from the depth of the rhododendron to the garlands of Dashain and Tihar. It
shows up as colour and warmth, never as ornament stamped onto the interface.

The table changes with who sits at it. Guests on their phones get generosity: soft
lifted cards, pill buttons, photo-forward menus and a serif voice for English
headings. Staff get the same palette held tight: smaller radii, faint shadows, dense
rows and short labels, because the kitchen, the floor and the register work under
time pressure. The kitchen display can switch to a dark maroon-black ground for the
pass.

**Key Characteristics:**
- Deep maroon primary on warm cream paper, with marigold as the one bright accent.
- Two densities from one palette: generous for guests, compact for staff.
- Japanese and English are equal: Japanese headings stay in the sans, because the
  serif has no kana.
- Order status is a fixed chip vocabulary that every staff screen shares.
- Money figures never wrap.

## Colors

A rich, warm palette: maroon carries the brand and every primary action, cream is
the paper, and marigold marks state and attention.

### Primary
- **Festival Maroon** (#7F1D2D): primary buttons, active tabs, the brand mark, the
  cancelled-chip outline and the focus ring (at 60% alpha on staff fields). Hover is
  #8C2438 and pressed or deep is #5C1220.
- **Cream on Maroon** (#FFF7E8): text and icons on maroon, about 9:1.
- **Maroon Tint** (#F8E1DC with #6B1424 ink): selected rows and soft emphasis.

### Secondary
- **Marigold** (#E8A317): the garland thread. It marks the placed-chip border, kitchen
  age warnings, the note border and the bump header on the kitchen display. It is never
  used for body text on cream.

### Neutral
- **Paper** (#FBF6EF): the page ground.
- **Surface** (#FFFBF5): cards, fields and sheets.
- **Ink** (#2A1A1E): body text. **Ink Soft** (#5F4750) and **Muted** (#7A5F66) are for
  secondary text.
- **Line** (#E7D5CC) and **Line Strong** (#D8BBAE): card edges and dividers.
  **Field Border** (#9A8082) is for field edges only, 3:1 on surface and page.

### Status
- **Danger** (#DC2626) is a hotter true red, so it never reads as brand maroon. Error
  text on its tint (#FDE3E0) uses **Danger Ink** (#9B1C1C).
- **Success** (#1E7A34) has a tint (#DDEEDD) and an ink (#14532D).
- **Urgent** (#E63E12 with white): staff calls and late orders.

### Named Rules
**The One Garland Rule.** Marigold marks state or attention, once per region. It is
never a decorative fill, a second brand colour or text on cream.

**The Ink-on-Tint Rule.** Text on any tint uses that tint's ink token (Danger Ink,
Success Ink, Maroon Tint Ink), never the saturated base colour.

## Typography

**Display Font:** Fraunces (self-hosted variable serif), with Hiragino Mincho, Yu
Mincho and Noto Serif JP as fallbacks. It is used for the brand, guest page titles and
the hero, in English only.
**Body Font:** Inter (self-hosted variable), then Noto Sans JP and the system Japanese
sans faces. It is clear at small sizes and pairs well with Japanese gothic faces.
**Label-Mono Font:** the system monospace, for order numbers, codes and printer
diagnostics.

### Hierarchy
- **Headline** (700, 24px, -0.01em): page titles on guest and staff screens.
- **Title** (600, 18px, -0.01em): section headings.
- **Body** (400, 15px, line-height 1.6): running text and rows.
- **Display** (Fraunces, 700): English brand and guest titles. Japanese headings stay in
  the sans.

**The Kana Rule.** When `lang="ja"`, headings use the sans family. The serif is only
for English.

## Layout

- Guest screens are phone-first, single column, with a floating bottom navigation.
- The admin keeps a sidebar on desktop. At 1180px and narrower there is no sidebar, and
  the Home tiles are the navigation.
- Common breakpoints: 560, 640, 767/768, 860, 900 and 1180px. Pages are verified at
  390, 768 and 1440 in EN and JA.
- Long admin selects pair with a search input (combobox).

## Elevation & Depth

The split is deliberate: guests get lift, staff get flatness.

**Shadow Vocabulary:**
- `--shadow-card`, `0 1px 2px rgb(42 26 30 / 0.05), 0 10px 30px -14px rgb(42 26 30 / 0.22)`:
  guest cards (product, cart line, order round, bill, pickup number).
- `--shadow-float`, `0 12px 32px -8px rgb(42 26 30 / 0.30), 0 2px 8px rgb(42 26 30 / 0.10)`:
  floating guest UI such as the bottom navigation and sheets.
- `--shadow-sm`, `--shadow-md` and `--shadow-lg`: staff buttons, popovers and dialogs.
  These are faint maroon-black shadows, never a coloured glow.

**The Warm Shadow Rule.** Every shadow is tinted with the ink colour (42 26 30).
There are no grey or chromatic halos.

## Shapes

- Guests: 16px cards and pill buttons (999px).
- Staff: 8px buttons and fields, 12px panels, 6px small controls.
- Status chips are fully rounded. A cancelled chip is an outline with no fill.

## Components

**Buttons.** Primary buttons are maroon with cream text: pill-shaped for guests
(22px side padding) and 8px with weight 600 and `--shadow-sm` for staff. Hover is
#8C2438. A disabled button is #D8C4BC with no shadow. Every submit button disables
while its request is in flight. Secondary buttons use the surface fill with a tint
on hover.

**Status chips.** Pill-shaped (`.admin-badge`). The text label is always present, and
the colour only repeats it. One vocabulary is shared by the board, the kitchen and service:
- placed: cream with a 2px marigold border
- cooking: marigold-gold (#F6D27A on #5F3B00)
- ready: green (#D9EAD3 on #245C2E)
- served: stone (#E8E0D8 on #5E554E)
- cancelled: maroon outline, no fill

**Cards.** Guest cards have a 16px radius with `--shadow-card`. Staff panels use the
surface fill with a hairline border.

**Inputs.** Staff fields use the surface fill, a #9A8082 field border, an 8px radius
and a maroon focus ring at 60% alpha.

**Kitchen display (signature).** A device choice, not an account setting. Dark mode
uses a #1C1215 page, #2A1A1E cards, cream text, #D9C6BC muted text and marigold
accents. The 10-minute age shows in #FF7A66. Every pair meets 4.5:1.

**Change card.** A confirmation pinned over the top of the content, never modal:
success tint, 2px success border, 16px radius, dismissed by a tap or after 5 seconds.

## Do's and Don'ts

### Do:
- **Do** take every colour from the Marigold & Maroon tokens. Change
  `docs/themes/theme-marigold.css` first, then the guest and staff stylesheets.
- **Do** keep guest screens generous (16px cards, pill buttons) and staff screens
  compact (8px).
- **Do** show money in full-width yen with separators (￥2,754), and never let a figure
  wrap.
- **Do** put text on a tint in that tint's ink token.
- **Do** meet WCAG 2.2 AA: 4.5:1 for text, 3:1 for field edges and focus rings.

### Don't:
- **Don't** replace Marigold & Maroon with a new look unless the owner asks for it.
- **Don't** use marigold as a fill, a gradient or text on cream.
- **Don't** set Japanese headings in Fraunces.
- **Don't** add coloured glows. Shadows are warm ink only.
- **Don't** add a sidebar to the admin at 1180px or narrower.
