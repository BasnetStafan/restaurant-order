-- Batch 8 (audit D10): indexes under the hot predicates.
-- The takeout status lookup and phone history scan by
-- phone / pickup number; the print worker's due-scan
-- filters pending jobs by their next attempt time; the
-- floor and receipt paths read print jobs by order; the
-- billing list filters sessions by status and close time.
CREATE INDEX orders_phone_created_idx
    ON orders (customer_phone, created_at);
CREATE INDEX orders_pickup_phone_idx
    ON orders (pickup_number, customer_phone);
CREATE INDEX print_jobs_due_idx
    ON print_jobs (status, next_attempt_at, id);
CREATE INDEX print_jobs_order_idx
    ON print_jobs (order_id, id);
CREATE INDEX table_sessions_status_closed_idx
    ON table_sessions (status, closed_at);
