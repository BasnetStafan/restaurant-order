#!/usr/bin/env bash
# run.sh - Run restaurant-order locally and open it in the browser.
#
# What it does:
#   1. Starts the PostgreSQL container (docker compose up -d).
#   2. Waits until the database accepts connections.
#   3. Builds and starts the server on http://localhost:3200
#      (migrations are applied automatically at startup; there is no test data).
#   4. Opens the top page in your Windows default browser.
#
# Stop with Ctrl+C. The database container keeps running afterwards;
# stop it with: docker compose stop

set -e
cd "$(dirname "$0")"

# Print the URLs needed while the app is running.
print_links() {
    echo "Links:"
    echo "  App:     http://localhost:3200"
    echo "  Mailpit: http://localhost:8025  (local email inbox)"
}


# If the app is already running, just open the page.
if curl -s -o /dev/null http://127.0.0.1:3200/ 2>/dev/null; then
    echo "Already running - opening the page."
    print_links
    cmd.exe /c start http://localhost:3200 >/dev/null 2>&1 || true
    exit 0
fi

# Secrets live ONLY in .env (uncommitted, gitignored): this
# tracked script carries none. Load it now, then fail fast with
# a clear message when a required value is missing - the app
# also refuses to boot without them, but naming the missing
# key here saves a build cycle. On a fresh checkout, copy
# .env.example to .env and fill it in.
if [ ! -f .env ]; then
    echo "run.sh: .env is missing - copy .env.example to .env and fill in the values." >&2
    exit 1
fi
set -a
. ./.env
set +a
for key in DB_PASSWORD APP_DB_PASSWORD; do
    if [ -z "${!key:-}" ]; then
        echo "run.sh: $key is not set in .env - see .env.example." >&2
        exit 1
    fi
done

if [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
fi


echo "==> Starting database container..."
docker compose up -d

echo "==> Waiting for the database..."
for i in $(seq 1 30); do
    if docker exec restaurant-db pg_isready -U restaurant -d restaurant_order >/dev/null 2>&1; then
        break
    fi
    sleep 1
done
# A silently expired wait used to fall through and start the
# app against whatever answers on :5432 - on this machine that
# is the agentic-db container, which owns the port and holds a
# different restaurant_order database. Fail loudly instead.
if ! docker exec restaurant-db pg_isready -U restaurant -d restaurant_order >/dev/null 2>&1; then
    echo "run.sh: the database did not become ready within 30 seconds." >&2
    echo "run.sh: if another project's container already owns host port 5432 (for example agentic-db), restaurant-db cannot start - check 'docker ps', free the port, or run the app via scripts/lib.sh restart_app, which uses the shared container on purpose." >&2
    exit 1
fi

echo "==> Building and starting the server (first build takes a while)..."
cargo run -p server &
SERVER_PID=$!
trap "kill $SERVER_PID 2>/dev/null || true" INT TERM

for i in $(seq 1 90); do
    if curl -s -o /dev/null http://127.0.0.1:3200/ 2>/dev/null; then
        echo "==> Server is up"
        print_links
        cmd.exe /c start http://localhost:3200 >/dev/null 2>&1 || true
        break
    fi
    sleep 1
done

echo "    Press Ctrl+C to stop the server."
wait $SERVER_PID
