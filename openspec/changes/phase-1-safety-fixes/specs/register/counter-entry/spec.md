# Spec Delta

## Purpose
Counter entry lets a cashier look at a table or takeout without changing anything; sessions and drafts are created only when the cashier adds the first item.

## ADDED Requirements

### Requirement: Looking is read-only
The system SHALL NOT open a table session or create a takeout draft when counter entry is merely viewed (choosing a table, switching to takeout mode, reloading). A session or draft MUST be created only by the first added line (a POST). A free table viewed in counter entry MUST stay free on the billing list and dashboard.

#### Scenario: View a free table
- **WHEN** a cashier picks a free table in counter entry and adds nothing
- **THEN** no table session is created, and the billing list does not show the table as occupied

#### Scenario: Add the first line
- **WHEN** the cashier then adds one item
- **THEN** a session is opened for the table and the line is in it

#### Scenario: Takeout mode
- **WHEN** a cashier switches counter entry to takeout and adds nothing
- **THEN** no takeout draft is created
