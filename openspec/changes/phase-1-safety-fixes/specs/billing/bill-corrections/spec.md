# Spec Delta

## Purpose
How staff correct a bill after it is frozen or settled (unlock, void, item return, refund slips, receipts on corrected bills), and how corrections appear in reports, so money only moves with the right permission and is counted once.

## ADDED Requirements

### Requirement: Unlocking a frozen bill needs register_admin and a reason
The system SHALL allow unlocking a bill-requested session only for staff holding `register_admin` in the session's branch, and SHALL require a non-empty reason. The reason MUST be stored in the audit entry. Staff without `register_admin` MUST be refused, and the bill MUST stay frozen with its discount intact.

#### Scenario: Kitchen account tries to unlock
- **WHEN** a kitchen-role account posts an unlock for a frozen ¥5,080 bill
- **THEN** the request is refused (403), the bill stays `bill_requested` at ¥5,080, and its bill discount is unchanged

#### Scenario: Manager unlocks with a reason
- **WHEN** a `register_admin` holder unlocks a frozen bill with the reason "wrong table"
- **THEN** the bill returns to open, and the audit log shows `billing.unlock` with the reason "wrong table"

#### Scenario: Unlock without a reason
- **WHEN** a `register_admin` holder submits an unlock with an empty reason
- **THEN** the bill stays frozen and the page says a reason is needed (EN: "An unlock needs a reason. Enter one and try again." / JA: 「ロック解除には理由が必要です。入力してからもう一度お試しください。」)

### Requirement: A void applies only to a settled bill
The system SHALL accept a bill void only when the session is closed (settled), and SHALL lock the session row for the length of the void. A void on an open or bill-requested session MUST be refused with a message pointing to item cancel or comp. A voided session MUST refuse new orders and new payments.

#### Scenario: Void on an open bill
- **WHEN** a `register_admin` holder voids an open session with a ¥500 part payment
- **THEN** the void is refused, no refund is written, and the page says open bills are corrected with cancel or comp (EN and JA)

#### Scenario: Ordering into a voided session
- **WHEN** a guest at a table whose closed session was voided tries to place an order in that session
- **THEN** no order is created in the voided session and no payment can be recorded against it

#### Scenario: Void form visibility
- **WHEN** staff open the bill page of an open or bill-requested session
- **THEN** the void form is not shown; it is shown only for a closed, not-yet-voided session to `register_admin` holders

### Requirement: An item return refunds the line's discounted amount
The system SHALL compute an item return from the line's amount after the bill discount. The bill discount MUST be allocated to lines the same way as the bill-discount rule (largest remainder within each tax class). Cumulative refunds on a line MUST NOT exceed the line's discounted amount, and refunds on a payment MUST NOT exceed what that payment captured.

#### Scenario: Return on a 50% discounted bill
- **WHEN** a bill of 2 × ¥1,000 (10%) with a 50% bill discount was paid ¥1,000, and one unit is returned
- **THEN** the refund is ¥500 and the refund slip shows ¥500 with tax included ¥45 (10%)

#### Scenario: Cap across repeated returns
- **WHEN** both units of that line are returned in two separate returns
- **THEN** the two refunds total ¥1,000, and a third return of the same line is refused

### Requirement: A void's refund slip shows what was refunded
The system SHALL print on a void refund slip the frozen bill's per-rate amounts minus earlier returns, apportioned across split payments by largest remainder, with tax extracted once per rate from those amounts. The slip's lines MUST be in a stable order.

#### Scenario: Void after a return
- **WHEN** a ¥9,550 bill (after a ¥500 bill discount) had a ¥480 return and is then voided
- **THEN** the void slips together show ¥9,070, not the undiscounted ¥10,050, and no returned line appears again

### Requirement: Corrections are counted once in reports
The system SHALL subtract a return from net sales only while its order is live. A return on an order that is later voided MUST NOT be subtracted again by the Day report, the X/Z closing figures or the range report.

#### Scenario: Return then void on the Day report
- **WHEN** a ¥9,550 bill has a ¥480 return and is then voided, with ¥9,550 refunded in total
- **THEN** the Day report and the X/Z show net sales ¥0 and 10% tax ¥0 for that bill, never negative

### Requirement: No receipt for a voided bill
The system SHALL refuse issuing a formal receipt and reprinting a paid receipt for a voided session. A formal receipt's amount MUST NOT exceed captured minus refunded, and it MUST be refused when that is ¥0. The buttons MUST NOT be offered on a voided bill.

#### Scenario: Formal receipt after a void
- **WHEN** a cashier requests a formal receipt for a voided, fully refunded ¥9,550 bill
- **THEN** no formal receipt record or print job is created, and the page explains why (EN and JA)

### Requirement: Takeout orders can be voided and refunded from the orders board
The system SHALL offer void and refund on a paid takeout order's card on the orders board to `register_admin` holders, each requiring a reason and confirmation, with the same rules and slips as dine-in corrections.

#### Scenario: Refund a picked-up takeout order
- **WHEN** a `register_admin` holder opens a picked-up, cash-paid ¥2,190 takeout order on the board and refunds it with a reason
- **THEN** a ¥2,190 refund is recorded, a refund slip is queued, and the card shows the order as refunded
