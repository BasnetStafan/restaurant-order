# Spec Delta

## Purpose
How a guest's add-to-cart behaves on the dine-in and takeout menus when it succeeds, is refused or fails, and in which language option choices are shown.

## ADDED Requirements

### Requirement: A failed add is never sent twice
The system SHALL NOT re-send an add-to-cart as a page submit when the request fails on the network. The item modal MUST stay open, the add button MUST become usable again, and the connection notice MUST tell the guest the connection was lost.

#### Scenario: Offline add
- **WHEN** a guest taps "Add to cart" in the item modal while offline
- **THEN** exactly one add request is attempted, the guest stays on the menu with the modal open, and no browser error page appears

### Requirement: A refused add says why
The system SHALL show the reason when the server refuses an add (sold out since the page loaded, option rule not met), in the guest's language, and MUST keep the item modal open. A refused add MUST NOT look like a success.

#### Scenario: Item sold out after the page loaded
- **WHEN** a guest adds an item that sold out after the menu loaded
- **THEN** the modal stays open and shows the sold-out message (EN: the catalogue's sold-out text / JA: its Japanese counterpart), and the cart count does not change

### Requirement: Option choices follow the guest's language
The system SHALL show option and value names on the guest cart and bill in English for an English guest, using the stored English names, falling back to the registered name when no English name exists.

#### Scenario: English cart with an option
- **WHEN** an English guest adds Kids Set with the option "Naan change: Cheese naan"
- **THEN** the cart and bill show "Naan change: Cheese naan", not 「ナン変更: チーズナン」

### Requirement: Reduced motion keeps the layout
The system SHALL keep the bottom navigation, cart bar and staff-call sheet fully on screen when the device asks for reduced motion. Reduced motion MUST only shorten or remove animations and transitions.

#### Scenario: Reduced motion on a phone
- **WHEN** a guest with reduced motion enabled opens the takeout menu at 390 px with an item in the cart
- **THEN** every bottom-nav tab and the cart bar are fully within the screen and tappable
