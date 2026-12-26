# Spec Delta

## Purpose
The "today" window on the kitchen display, service view, orders board, billing list, failed-print count and takeout status lookup follows the branch's business date, so no open ticket disappears between midnight and a later business-day start.

## ADDED Requirements

### Requirement: Floor screens use the branch business date
The system SHALL show on the KDS columns, service view, orders board counts and lists, billing list, failed-print count and takeout status lookup the orders of the branch's current business date (from its business-day start), not of the JST calendar day. Together with the KDS leftovers strip, every open order MUST be visible at every moment.

#### Scenario: Late-closing shop after midnight
- **WHEN** a branch's business day starts at 04:00, an order was placed at 23:30, and staff open the KDS at 01:00
- **THEN** the order appears in the KDS columns (current business date), and the leftovers strip does not show it twice

#### Scenario: Midnight cutoff unchanged
- **WHEN** a branch's business day starts at 00:00
- **THEN** the screens show the same orders as before this change

#### Scenario: Takeout status lookup after midnight
- **WHEN** a guest of that 04:00-cutoff branch looks up a 23:30 takeout order at 01:00
- **THEN** the order is found
