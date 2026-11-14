# restaurant-order

A restaurant order system on the same stack as agentic-commerce:
Rust / Axum, Askama + htmx, PostgreSQL (sqlx), server-rendered
UI - customers in Japanese (the dine-in front has an English
toggle, Japanese by default), staff in English.

- Customers order from their own phones: QR table ordering for
  dine-in, and takeout ordering.
- Placing an order prints a kitchen ticket; billing prints a
  receipt. Printing is server-side ESC/POS over the shop LAN -
  see docs/RESTAURANT_ORDER_SPEC.md and docs/HARDWARE.md.

## Run locally

    cp .env.example .env   # fill in the two database passwords
    ./run.sh               # http://localhost:3200

The database is the docker-compose PostgreSQL (db name
`restaurant_order`). Migrations run at startup.

## Status

Sessions 0-5 are built and verified (uncommitted, pending
review): foundation and staff auth (0-1), dine-in QR table
ordering with options and a shared table cart (2), ESC/POS
printing with a supervised worker (3), takeout with daily
pickup numbers (4), and billing with KOMOJU test-mode
payments - bill freeze, split payments, counter fallback,
receipts, takeout prepay, the webhook receiver (5). The
staff surface is at /admin; the first account is created at
boot from the STAFF_EMAIL / STAFF_PASSWORD pair in .env (only
while no staff account exists, minimum 12 characters). The
full plan and per-session verification notes are in
docs/RESTAURANT_ORDER_SPEC.md. What was brought in from
agentic-commerce, and what was deliberately left behind, is
recorded in docs/BRING_IN_INVENTORY.md.
