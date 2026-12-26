# release-scope

## ADDED Requirements

### Requirement: Takeout can be switched off per branch
Each branch SHALL have a takeout on/off setting in shop settings, off by default. While it is off, guest takeout pages SHALL show a not-available page and staff takeout screens SHALL be gated, without deleting takeout code or data. Dine-in SHALL be unaffected.

#### Scenario: Guest opens takeout while off
- **WHEN** a guest opens `/takeout` for a branch with takeout off
- **THEN** a "Takeout is not available" page shows in the guest's language and nothing is created

#### Scenario: Staff counter entry while off
- **WHEN** staff open counter entry in takeout mode, or post with `mode=takeout`, in a branch with takeout off
- **THEN** the staff not-available page shows and no draft, line or order is created

#### Scenario: A save without the switch field
- **WHEN** a shop-settings post leaves out the takeout field
- **THEN** the stored setting is unchanged

### Requirement: Invoice issuer details come from shop settings
Shop settings SHALL let each branch set the issuer name, address, phone and invoice registration number. A registration number that is not T plus 13 digits SHALL save with a warning, never a block. The formal receipt and the refund slip SHALL print each detail only when it is set.

#### Scenario: Registration number mismatch
- **WHEN** staff save "T123"
- **THEN** the profile saves "T123" and the form warns beside the field

#### Scenario: Empty details
- **WHEN** the issuer, address, phone and registration number are empty
- **THEN** the formal receipt and the refund slip print only the shop name in their shop block

### Requirement: Square stays unreachable without credentials
With no Square credentials configured, no Square UI SHALL show, and the Square bill routes SHALL answer 404.

#### Scenario: Square route without credentials
- **WHEN** staff post to `/admin/billing/{id}/square` with no Square configured
- **THEN** the answer is 404 and nothing is written
