#!/usr/bin/env bash
# One-off history backfill for saved bill-discount shares
# (workbook spec-alignment §6.3). Dry run unless --apply.
# Take and prove a pg_dump first (CLAUDE.md) before --apply.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
. ~/.cargo/env
cargo build -q -p server --bin backfill_discount_shares
set -a; . ./.env; set +a
exec ./target/debug/backfill_discount_shares "$@"
