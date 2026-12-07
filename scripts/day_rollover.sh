#!/usr/bin/env bash
# Runs one day-rollover pass now (workbook spec-alignment
# §9.1) and prints the counts. --dry-run changes nothing.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
. ~/.cargo/env
cargo build -q -p server --bin day_rollover
set -a; . ./.env; set +a
exec ./target/debug/day_rollover "$@"
