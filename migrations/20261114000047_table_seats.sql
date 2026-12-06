-- Seats per table (Part B): how many guests a table seats.
-- Optional: NULL means not recorded. Shown on the admin
-- tables form and list and on the floor tile.
ALTER TABLE dining_tables
    ADD COLUMN seats INTEGER CHECK (seats IS NULL OR seats BETWEEN 1 AND 99);
