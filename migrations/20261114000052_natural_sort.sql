-- DV-12: natural order for labels (Table-2 before Table-10):
-- an ICU collation that compares digit runs as numbers.
CREATE COLLATION IF NOT EXISTS natural_sort (provider = icu, locale = 'und-u-kn');
