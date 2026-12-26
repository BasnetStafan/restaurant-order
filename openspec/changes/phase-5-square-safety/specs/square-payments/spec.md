# Spec Delta

## Purpose

Square Terminal payments and refunds never collect, refund or record the same money twice, never record money that did not move, and always appear in the day's books.

## ADDED Requirements

### Requirement: One collection at a time per bill
A counter payment SHALL be limited to the bill's balance minus captured payments minus pending Square checkouts.

#### Scenario: Cash while a checkout is pending
- **WHEN** a ¥1,300 bill has a pending ¥1,300 Square checkout and staff record ¥1,300 cash
- **THEN** the payment is refused with the remaining collectable amount (¥0) and nothing is recorded

### Requirement: Captures are locked and visible
A Square capture SHALL be applied under the branch's register lock. A capture on a bill that is no longer waiting for payment SHALL raise an alert.

#### Scenario: Capture after the bill closed by other means
- **WHEN** a checkout completes after the bill was closed
- **THEN** the payment is recorded as captured and one `capture_on_closed_bill` alert is raised

### Requirement: Square refunds are recorded before they are sent
A Square refund SHALL be committed as a request before Square is called, and the Square call SHALL use an idempotency key unique to that request. The refund ledger SHALL stay append-only: its row SHALL be written once, when Square accepts, carrying Square's refund id. A refusal SHALL leave the ledger untouched and be audited; an unknown outcome SHALL keep the request sending, and the amount and lines it returns SHALL be unavailable to other returns until Square answers.

#### Scenario: Two identical returns
- **WHEN** staff return one unit of a three-unit Square line twice
- **THEN** Square receives two refunds with different keys and the books show two refunds

#### Scenario: Square does not answer
- **WHEN** the refund call times out
- **THEN** the request stays sending, nothing is in the ledger yet, staff see that it is being confirmed, and the sweep settles it with Square's answer

#### Scenario: The held unit
- **WHEN** a request is sending and staff return the same unit again
- **THEN** the second return is refused

#### Scenario: Square refuses
- **WHEN** Square answers the refund with an error
- **THEN** no refund row exists and the attempt is audited

### Requirement: Square refund status is followed
The app SHALL record a Square refund's later status from `refund.updated` webhooks and the sweep, without rewriting the ledger row, and SHALL raise an alert and tag the refund on the bill when it fails or is rejected.

#### Scenario: Refund completes
- **WHEN** Square reports the refund COMPLETED
- **THEN** the refund's recorded Square status becomes COMPLETED and the ledger row is unchanged

### Requirement: Void respects Square money
Voiding a bill SHALL be refused while it has a captured Square payment with an unrefunded remainder or a pending Square checkout.

#### Scenario: Void a Square-paid bill
- **WHEN** staff void a closed bill paid by Square
- **THEN** the void is refused with a message to refund the Square payment through Returns first

### Requirement: Z-close waits for Square
The register close SHALL be refused while a Square checkout is pending or a Square refund is `sending` in that branch.

#### Scenario: Close with a pending checkout
- **WHEN** the manager closes the day while a checkout is pending
- **THEN** the close is refused and names the pending Square payment

### Requirement: Square is in the books
The daily summary, the register closing, the closing slip and the Day report SHALL show Square sales as their own method, dated by capture time.

#### Scenario: Day with a Square sale
- **WHEN** a ¥800 Square payment is captured and the day is closed
- **THEN** the closing shows Square ¥800 and the closed-day Day report still shows it

### Requirement: Create outcomes never lose a payment
A refused checkout create SHALL mark the payment failed. An unknown outcome SHALL keep it pending, and the sweep SHALL re-send the same idempotent create to attach the checkout.

#### Scenario: Create times out
- **WHEN** the create call times out but Square made the checkout
- **THEN** the payment stays pending, the sweep attaches the checkout, and its completion settles the bill

### Requirement: Bounded calls and readable alerts
Square HTTP calls SHALL time out (5 s connect, 10 s total). At most one open alert SHALL exist per payment and reason, and open alerts SHALL show on the bill page and in the dashboard's attention list.

#### Scenario: Repeated mismatch
- **WHEN** a mismatched amount is seen by ten sweeps
- **THEN** one alert exists and the bill page shows it
