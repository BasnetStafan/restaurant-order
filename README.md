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

Session 0 (foundation) and Session 1 (staff auth + the English
staff back office: login, dashboard, menu categories/items,
dining tables with one-time QR tokens, audit log) are in place.
The staff surface is at /staff; the first account is created at
boot from the STAFF_EMAIL / STAFF_PASSWORD pair in .env (only
while no staff account exists, minimum 12 characters). Phone
ordering (Session 2) and printing (Session 3) follow the spec
in docs/RESTAURANT_ORDER_SPEC.md. What was brought in from
agentic-commerce, and what was deliberately left behind, is
recorded in docs/BRING_IN_INVENTORY.md.
