-- Foundation for restaurant-order (2026-11-14).
-- Shared audit trigger: every mutable table in this project carries
-- updated_at, maintained by this trigger (same pattern as agentic-commerce).
-- Tables and their triggers arrive with the features that create them.

CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$;
