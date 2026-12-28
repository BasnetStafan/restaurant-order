# table-access

## ADDED Requirements

### Requirement: Scanning joins the visit as a numbered phone
Scanning a table's QR SHALL open the table's visit when none is open, or join the open one. Each joining phone SHALL be recorded as Phone 1, 2, 3… of that visit, with no staff step.

#### Scenario: Three phones at a free table
- **WHEN** three phones scan a free table's QR in turn
- **THEN** one visit opens, the phones become Phone 1, 2 and 3, and they share one cart

### Requirement: Changing actions need a live phone right
Every dine-in action that changes something SHALL require a phone right: the phone's row in the bound, unclosed visit, not removed. The placement SHALL re-check the right inside the order transaction under the session lock.

#### Scenario: Removed phone
- **WHEN** staff remove Phone 2 and Phone 2 then adds an item
- **THEN** the add is refused with the visit-ended page, the other phones carry on, and an access event is recorded

### Requirement: A billed-out phone never joins another party's visit
When a visit closes, its phones SHALL keep a note of the table and the business date. For the rest of that date, opening the table's link from that phone SHALL open a new visit when the table is free, SHALL join a visit started again by a phone of the same paid visit, and SHALL NOT join any other visit, also when that visit opens at the same moment. A visit a new phone also joined SHALL NOT link the parties before and after it. A visit that only such phones joined and nobody used for 15 minutes SHALL close when another phone scans.

#### Scenario: Reopened link after payment
- **WHEN** a phone of a paid visit reopens the table's link the same business date, while another party is ordering
- **THEN** no visit is joined, the phone sees "Your visit to this table has ended", and a refused join is recorded

#### Scenario: Ordering again the same day
- **WHEN** a phone of a paid visit opens the table's link the same business date and the table is free
- **THEN** a new visit with its own bill opens, and the paid visit does not change

#### Scenario: Second table scanned before the bill is paid
- **WHEN** a phone joins table A, scans table B, the A bill is paid by the others, another party opens a visit at A, and the phone opens A's link
- **THEN** it is not joined to that visit, sees "Your visit to this table has ended", and a refused join is recorded

#### Scenario: Next business date
- **WHEN** the same phone opens the link on the next business date
- **THEN** it opens or joins normally

### Requirement: Refused attempts are recorded and shown
Refused joins, adds, orders and actions SHALL be recorded append-only and shown as "Blocked attempt · {time}" on the table's tile and the orders board for the rest of the business date. Nothing refused SHALL create a cart line, an order or a print job.

#### Scenario: Crafted place after the bill closed
- **WHEN** a phone of a closed visit posts a place-order request
- **THEN** no order or print job is created and the tile shows a blocked attempt

### Requirement: Each round names its phone
Each dine-in order SHALL store the phone that placed it. The board, the bill (S-12) and the guest's orders page SHALL show "Phone n", or "Staff entry" for counter rounds. The kitchen slip SHALL NOT show it.

#### Scenario: Labels
- **WHEN** Phone 2 places a round and staff add a counter round
- **THEN** S-12 shows "Phone 2" and "Staff entry" on those rounds

### Requirement: Staff may remove or reset phones
Remove phone and Reset phones SHALL need `service` or `billing`, SHALL answer 404 for another branch's visit, and SHALL be audited. A removed phone SHALL see the visit-ended page for that visit. After a reset, every phone SHALL scan again to rejoin.

#### Scenario: Kitchen account
- **WHEN** an account with neither permission posts Remove phone
- **THEN** the answer is 403 and nothing changes
