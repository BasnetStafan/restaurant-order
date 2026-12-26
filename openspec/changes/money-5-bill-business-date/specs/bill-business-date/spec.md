# bill-business-date

## ADDED Requirements

### Requirement: A bill counts on one business date
Every money figure of a bill (sales, tax by rate, discounts, payments) SHALL count on the bill's single business date, its settlement business date, in the Day report, the X/Z summary, the closing and the receipt.

#### Scenario: Dinner across the cutoff
- **WHEN** a bill has orders at 23:50 and 00:10 and is paid at 00:30, with a 00:00 cutoff
- **THEN** the whole bill (both orders, its tax, its payment) counts on the paid date, and that date's tax equals the receipt's tax

### Requirement: A closed bill date refuses changes
Comp, bill discount and void SHALL be refused on a bill whose business date is Z-closed.

#### Scenario: Void after the close
- **WHEN** staff void a bill whose date was Z-closed
- **THEN** the void is refused with the closed-date message

### Requirement: A partly-paid bill refuses the Z-close
The Z-close SHALL be refused while any bill of the branch has captured payments but is not settled. The refusal SHALL name the table.

#### Scenario: Part payment before the close
- **WHEN** a bill has ¥2,000 captured of a larger total and staff run the Z-close
- **THEN** the close is refused, naming the table, and no closing is recorded
