-- One QR per party (WORKBOOK_QR_PER_PARTY): set when the bill of
-- the table's visit is paid, cleared when staff make a new QR.
-- While it is set, the table's current QR opens nothing.
ALTER TABLE dining_tables ADD COLUMN qr_retired_at TIMESTAMPTZ;
