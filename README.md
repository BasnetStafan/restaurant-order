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

The full system is built: dine-in QR table ordering with a shared
table bill, takeout with daily pickup numbers, and a staff register
in the style of a modern POS - counter order entry with hold/recall,
billing with split KOMOJU payments plus cash/card at the counter,
item and bill discounts, voids and refunds, register cash
management, day closing with cash reconciliation, and sales
reports. The staff UI runs on desktop and smartphone layouts.
Printing targets ESC/POS, StarPRNT and CloudPRNT
(Star mC-Print3) printers. The staff surface is at /admin; the
first account is created at boot from the STAFF_EMAIL /
STAFF_PASSWORD pair in .env (only while no staff account exists,
minimum 12 characters). The full specification is in
docs/RESTAURANT_ORDER_SPEC.md.
