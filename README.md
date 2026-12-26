# TIMuRu — restaurant ordering

TIMuRu runs a restaurant's ordering, kitchen and register: Rust / Axum,
Askama + htmx, PostgreSQL (sqlx), server-rendered pages. Guest and staff
screens are bilingual (Japanese and English).

- Guests order from their own phones: a QR code per table for dine-in,
  and takeout ordering with pickup numbers.
- The kitchen works from printed tickets and the kitchen display; the
  service view tracks what is ready.
- The register handles counter order entry with hold and recall, the
  table bill with split payments (cash and external card), item and bill
  discounts, voids and returns, cash management, the day closing (X and
  Z) and sales reports.
- Printing: ESC/POS and StarPRNT over the shop LAN, or CloudPRNT, where
  the printers poll the server (Star mC-Print3). See docs/HARDWARE.md.

The specification is docs/RESTAURANT_ORDER_SPEC.md. Running a shop's
installation (install, deploy, backups, restore) is docs/OPERATIONS.md.

## Run locally

    cp .env.example .env    # fill in POSTGRES_PASSWORD, DB_PASSWORD (the same
                            # value), APP_DB_PASSWORD, STAFF_EMAIL, STAFF_PASSWORD
    ./run.sh                # starts the database container, builds, serves
                            # http://localhost:3200

The first staff account is created at startup from `STAFF_EMAIL` /
`STAFF_PASSWORD` (12 or more characters), only while no staff account
exists; it holds every permission. The staff surface is `/admin`. In
development, migrations run at startup; a fresh database starts empty
(branch 1 with its shop profile and printer settings, no menu).

Every environment variable the app reads is listed in `.env.example`;
settings are in `config.toml` (read once at startup).

## Checks and tests

    . ~/.cargo/env && scripts/check.sh   # templates, fmt, clippy, tests, docs, audit
    scripts/test_<area>.sh               # suites against the running dev app

Run suites one at a time against the dev app on port 3200, then
`scripts/cleanup_fixtures.sh` (it takes a proven backup first).

## Release

    scripts/build_release.sh             # dist/timuru-<sha>/ and .tar.gz
    scripts/provision.sh --proof         # proves a clean installation database

See docs/OPERATIONS.md for the production install and deploy.
