# Spec Delta

## Purpose
Who may reprint which printed documents, how a copy is marked, and that a copy never repeats a side effect of the original such as opening the cash drawer.

## ADDED Requirements

### Requirement: A reprint never opens the cash drawer
The system SHALL NOT include the drawer kick in any reprinted job. The drawer MUST open only on a cash payment's original receipt or on the explicit drawer-open action, and each drawer open MUST be audited.

#### Scenario: Reprint a cash receipt
- **WHEN** a cashier reprints the receipt of a bill paid in cash
- **THEN** the printed copy contains no drawer-kick command

### Requirement: Reprint permissions follow the paper
The system SHALL allow reprinting customer paper (receipt, formal receipt, bill slip, refund slip) only to staff holding `billing`, closing reports only to `register_admin`, and kitchen tickets to staff with board access (orders, kitchen or service). Drawer jobs MUST NOT be reprinted.

#### Scenario: Kitchen account reprints a receipt
- **WHEN** a kitchen-role account posts a reprint of a receipt job
- **THEN** the request is refused (403) and no job is queued

#### Scenario: Kitchen account reprints a kitchen ticket
- **WHEN** a kitchen-role account reprints a kitchen ticket
- **THEN** a copy is queued and prints with "** REPRINT **"

#### Scenario: Drawer job reprint
- **WHEN** anyone requests a reprint of a drawer job
- **THEN** the request is refused with a message (EN and JA), and no kitchen slip or drawer kick is produced

### Requirement: Every copy is marked as a copy
The system SHALL print 【再印刷】 on every reprinted receipt, bill slip, formal receipt, refund slip and closing report. A reprinted kitchen ticket keeps its English "** REPRINT **" mark (kitchen tickets are English, owner decision 2026-12-12). A reprinted formal receipt MUST additionally show （再発行）, so it cannot pass as a second original.

#### Scenario: Formal receipt reprint
- **WHEN** a formal receipt job is reprinted
- **THEN** the copy shows 【再印刷】 and （再発行）, and refers to the same issuance record as the original

### Requirement: Each kind reprints as itself
The system SHALL render a reprint of a refund slip as that refund slip and a reprint of a closing report as that report. The copy MUST keep its link to the original record (refund, closing or formal receipt) from the moment it is queued.

#### Scenario: Reprint a refund slip
- **WHEN** a `billing` holder reprints a refund slip job
- **THEN** the copy prints the same refund's slip with 【再印刷】 and does not fail with "job has no order"
