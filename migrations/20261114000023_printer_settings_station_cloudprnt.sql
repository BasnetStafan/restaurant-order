-- Migration 23: per-station CloudPRNT credentials
-- (review programme Batch 3b, S3-05, 2026-11-22).
--
-- The kitchen and counter printers used to share ONE
-- CloudPRNT Basic-auth pair, while the station a request
-- belongs to is routed by the self-asserted MAC address:
-- either printer's credential therefore authenticated
-- the other station's polls, and a leaked counter
-- credential could pull (and confirm away) kitchen jobs.
-- Each station may now carry its OWN pair on the
-- settings row. A station with no pair of its own keeps
-- using the shared pair, so existing deployments behave
-- exactly as before until the operator sets the pairs.
ALTER TABLE printer_settings
    ADD COLUMN kitchen_cloudprnt_username TEXT,
    ADD COLUMN kitchen_cloudprnt_credential TEXT,
    ADD COLUMN counter_cloudprnt_username TEXT,
    ADD COLUMN counter_cloudprnt_credential TEXT;
