# Spec Delta

## Purpose
Every branch has its own printer settings from the moment it exists, so its Printers screen can save and its orders queue kitchen tickets and receipts.

## ADDED Requirements

### Requirement: A new branch starts with printer settings
The system SHALL create a printer-settings record for a branch in the same transaction that creates the branch. Branches that existed before this change without one MUST receive one. The Printers form MUST be able to save a branch's settings on first use.

#### Scenario: Configure a new branch's printers
- **WHEN** a manager creates a branch through the branch form, opens Printers, and saves TCP 127.0.0.1:9100 ESC/POS for both stations
- **THEN** the save succeeds without a "changed after you opened this form" refusal

#### Scenario: First order in a new branch prints
- **WHEN** a guest orders in that branch after its printers are saved
- **THEN** a kitchen ticket job is queued for the order
