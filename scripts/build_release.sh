#!/bin/bash
# build_release.sh — build a TIMuRu release bundle (release audit B6,
# WORKBOOK_OPERABLE_RELEASE OR-01).
#
#   scripts/build_release.sh            -> dist/timuru-<git sha>/ + .tar.gz
#
# The bundle runs without the source tree. Templates are compiled
# into the binary and migrations are embedded, so neither is copied.
#   bin/server                     the optimised server binary
#   assets/                        static assets (uploads excluded:
#                                  they live in uploads_dir on the host)
#   config/config.production.toml.example
#   deploy/                        systemd units and the env template
#   scripts/backup_db.sh           proven backup (nightly timer)
#   scripts/deploy.sh              backup -> provision -> switch -> restart
#   OPERATIONS.md                  install, deploy, backup, restore
#   VERSION                        commit and build time
# A working tree with uncommitted changes gets a "-dirty" suffix.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
. ~/.cargo/env 2>/dev/null || true

SHA=$(git rev-parse --short HEAD)
DIRTY=""
[ -z "$(git status --porcelain)" ] || { SHA="$SHA-dirty"; DIRTY=" (plus uncommitted changes)"; }
NAME="timuru-$SHA"
OUT="$ROOT/dist/$NAME"

echo "build_release: cargo build --release -p server"
cargo build --release -p server --bin server

rm -rf "$OUT"
mkdir -p "$OUT/bin" "$OUT/config" "$OUT/deploy" "$OUT/scripts"
install -m 0755 target/release/server "$OUT/bin/server"
# Static assets without uploaded photos (host data, not release data).
rsync -a --exclude 'images/uploads/' views/assets/ "$OUT/assets/"
install -m 0644 deploy/config.production.toml.example "$OUT/config/"
install -m 0644 deploy/timuru.service deploy/timuru-backup.service \
  deploy/timuru-backup.timer deploy/timuru.env.example "$OUT/deploy/"
install -m 0755 scripts/backup_db.sh scripts/deploy.sh "$OUT/scripts/"
install -m 0644 docs/OPERATIONS.md "$OUT/OPERATIONS.md"
# The release menu seed (server --seed-menu <bundle>/seed/menu).
mkdir -p "$OUT/seed/menu/photos"
install -m 0644 seed/menu/menu.json "$OUT/seed/menu/"
install -m 0644 seed/menu/photos/*.jpg "$OUT/seed/menu/photos/"
{
  echo "commit $(git rev-parse HEAD)$DIRTY"
  echo "built $(date -Is)"
  echo "rustc $(rustc --version)"
} > "$OUT/VERSION"

tar -C "$ROOT/dist" -czf "$ROOT/dist/$NAME.tar.gz" "$NAME"
echo "build_release: $OUT"
echo "build_release: $ROOT/dist/$NAME.tar.gz ($(du -h "$ROOT/dist/$NAME.tar.gz" | cut -f1))"
