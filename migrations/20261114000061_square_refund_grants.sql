-- Square refunds have a lifecycle (WORKBOOK_SQUARE_PAYMENTS
-- section 3.4): the reservation row is updated when Square
-- answers (its refund id and status), and removed when
-- Square refuses the refund. The app role needs the same
-- UPDATE/DELETE it already holds on the other lifecycle
-- tables (payments, payment_alerts).
GRANT UPDATE, DELETE ON refunds TO restaurant_app;
GRANT DELETE ON refund_items TO restaurant_app;
