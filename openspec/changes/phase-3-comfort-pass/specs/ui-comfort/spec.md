# Spec Delta

## Purpose

How TIMuRu's staff and guest screens fit a phone and a tablet: what is above the fold, how big a target is, what contrast text keeps, and how much a guest page weighs.

## ADDED Requirements

### Requirement: Home navigation above the fold on tablets and phones
At viewport widths of 1180 px and below, the Home page SHALL show its navigation tiles before the setup checklist, and the checklist SHALL render as one line with its progress and a link to the setup page.

#### Scenario: Phone Home
- **WHEN** a manager with open setup steps opens Home at 390 × 844
- **THEN** the first navigation tile starts within the first screen and the setup line sits below the tiles

#### Scenario: Desktop Home unchanged
- **WHEN** the same manager opens Home at 1440 px
- **THEN** the full setup card shows above the tiles as before

### Requirement: No focus zoom on touch screens
Admin text inputs, selects and textareas SHALL compute to at least 16 px on coarse pointers at 1180 px and below, and guest quantity fields SHALL be at least 16 px at every width.

#### Scenario: Admin field on a phone
- **WHEN** an admin page is opened at 390 px with a coarse pointer
- **THEN** every visible text input, select and textarea has a computed font size of at least 16 px

### Requirement: Bill leads with its next action
The staff bill SHALL place the action block for its state directly after the totals: start billing and the discount when open, the payment panel when billing, and reprint and formal receipt when closed. Return and void forms SHALL appear only when the bill has at least one payment, inside a closed disclosure, and the "Go to payment" link SHALL render only when the payment panel exists.

#### Scenario: Open bill
- **WHEN** a cashier opens an open bill with no payments
- **THEN** "Start billing" appears before the items, no return or void form is in the page, and no "Go to payment" link is shown

#### Scenario: Paid bill
- **WHEN** a cashier opens a closed bill with a payment
- **THEN** the return and void forms are inside a closed "Returns and voids" disclosure and the return submit is not a primary button

### Requirement: Orders board fits a phone
At 767 px and below, the orders board SHALL keep its filters in one closed disclosure (open when a filter is set), show the failed-print list collapsed under its banner with "Reprint all" visible, and keep each disclosure's open state across the 30-second refresh.

#### Scenario: Floor phone
- **WHEN** the board with failed print jobs is opened at 390 × 844
- **THEN** the first order card starts within the first 1.2 screens (y ≤ 1000) and "Reprint all" is visible without opening anything

### Requirement: Counter entry on narrow screens
At 900 px and below, the counter's action bar SHALL be a single row fixed at the bottom, containing a control showing the line count and total that opens the order slip as a bottom sheet, and the first menu tile SHALL be visible without scrolling once a table is chosen.

#### Scenario: Phone counter
- **WHEN** a cashier picks a table at 390 × 844
- **THEN** the action bar is at most 80 px tall, at least one menu tile is fully visible, and tapping the count control shows the slip

### Requirement: Targets and contrast
Primary-path links and controls on touch screens SHALL be at least 24 × 24 px (44 px where the audit measured a primary action), the account menu SHALL be at least 44 × 44 px, and error text and placeholders SHALL meet 4.5:1 contrast.

#### Scenario: Account menu on a phone
- **WHEN** an admin page is opened at 390 px
- **THEN** the account menu summary measures at least 44 × 44 px

### Requirement: Printer errors in plain words
Staff screens SHALL show a failed print job's error as a catalogue sentence chosen by error class in the staff language, with the raw text only inside a disclosure.

#### Scenario: Connection refused
- **WHEN** a job failed with "connect failed: Connection refused"
- **THEN** the board shows the catalogue sentence telling staff to check the printer's power and network, in EN or JA

### Requirement: Guest pages are light and keep the dish in view
Guest pages SHALL load a logo of at most 20 KB, menu cards SHALL offer a 320 px photo variant through `srcset`, the item sheet's add row SHALL stay visible at the bottom of the sheet, the sheet SHALL keep keyboard focus inside while open, and browser Back SHALL close an open sheet instead of leaving the page.

#### Scenario: Item sheet on a phone
- **WHEN** a guest opens an item with options at 390 × 844
- **THEN** the add button is visible without scrolling the sheet

#### Scenario: Back with the sheet open
- **WHEN** a guest presses Back with the item sheet open
- **THEN** the sheet closes and the menu stays on the same page and scroll position

#### Scenario: Guest weight
- **WHEN** the takeout menu loads at 390 px
- **THEN** the logo request is at most 20 KB and card images are requested from the 320 px variant where it exists

### Requirement: Guest copy and prices
Guest cards SHALL state the tax once with its class, all guest prices SHALL use the full-width ￥, add buttons SHALL name the dish for assistive technology, and the English cart SHALL read "10% items".

#### Scenario: Card tax line
- **WHEN** the takeout menu renders in EN
- **THEN** each card shows one price line with "tax incl." and the rate, and no second tax line
