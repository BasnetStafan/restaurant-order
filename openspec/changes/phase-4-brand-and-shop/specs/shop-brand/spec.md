# Spec Delta

## Purpose

Which words and pictures belong to the TIMuRu product and which belong to the shop that installed it, on guest and staff surfaces.

## ADDED Requirements

### Requirement: Shop homepage copy is shop data
The guest homepage SHALL take its tagline, hero title, story title, story text, marquee text and story photo from the branch's shop profile, in the guest's language with Japanese as the fallback. An empty tagline, story or marquee SHALL hide its block; an empty hero title SHALL show the product's neutral default.

#### Scenario: Showcase shop
- **WHEN** a guest opens the homepage of the showcase installation
- **THEN** the page shows the showcase shop's tagline, hero, story and marquee as stored in its shop profile, in EN or JA

#### Scenario: A new shop with no copy yet
- **WHEN** the homepage copy fields of the shop profile are empty
- **THEN** the page shows the shop name and the neutral hero title, and shows no tagline, story or marquee, and no other shop's words

#### Scenario: Owner edits the copy
- **WHEN** an account with the settings permission saves new homepage copy in Settings → Shop
- **THEN** the homepage shows the new copy on the next load, and an audit row records the change

### Requirement: Product identity on staff surfaces
Staff page titles, the staff top bar, the login card, the kitchen display and the service view SHALL name the product "TIMuRu" and SHALL NOT print a shop's name as a literal.

#### Scenario: Staff titles
- **WHEN** any staff page renders
- **THEN** its title ends with "TIMuRu" and the word "Timmur" appears nowhere in the template output except where shop data is shown

### Requirement: Guest titles use the shop name
Guest page titles that do not set their own SHALL use the shop name from the shop profile.

#### Scenario: Info page title
- **WHEN** a guest opens an info page
- **THEN** the browser title contains the shop profile's name

### Requirement: No dish looked up by name
The homepage SHALL NOT look up a menu item by a fixed name. The story photo SHALL be the chosen story item's photo, or the hero photo when none is chosen.

#### Scenario: No story item chosen
- **WHEN** no story item is set
- **THEN** the story block (when it has text) uses the hero photo
