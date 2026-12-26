#!/bin/bash
# seed_menu.sh — add the release menu to an installation
# database (WORKBOOK_MENU_HOMEPAGE D1).
#
#   scripts/seed_menu.sh <dbname>   seed <dbname> from seed/menu
#   scripts/seed_menu.sh --proof    provision a scratch database, seed it,
#                                   prove a second run changes nothing,
#                                   then drop it
#
# The seed adds 11 categories and 87 dishes, each with its own
# photo copied into the installation's uploads_dir, to the
# default branch, and the 4 homepage story sections with
# their categories. It is insert-only: what already exists (by
# English name) is left exactly as the owner has it.
#
# Run it after provision.sh. SEED_CONFIG and SEED_ENV_FILE
# (default config.toml and .env) point it at another
# installation's settings and secrets, as PROVISION_CONFIG
# does for provision.sh; the settings file's [database] name
# is replaced by <dbname>. SEED_DIR overrides the data
# directory (default seed/menu; a release bundle carries it
# as seed/menu too). SERVER_BIN overrides the binary.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
CONTAINER=${PROVISION_CONTAINER:-agentic-db}
SUPERUSER=${PROVISION_SUPERUSER:-agentic}
CONFIG_SRC=${SEED_CONFIG:-config.toml}
ENV_FILE=${SEED_ENV_FILE:-./.env}
SEED_DIR=${SEED_DIR:-$ROOT/seed/menu}
SERVER_BIN=${SERVER_BIN:-}
if [ -z "$SERVER_BIN" ]; then
  if [ -x target/release/server ]; then SERVER_BIN=target/release/server; else SERVER_BIN=target/debug/server; fi
fi

usage() { sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
[ $# -eq 1 ] || usage
PROOF=0
case "$1" in
  --proof) PROOF=1; DB="restaurant_order_seed_proof" ;;
  -*) usage ;;
  *) DB="$1" ;;
esac
[[ "$DB" =~ ^[a-z_][a-z0-9_]*$ ]] || { echo "seed_menu: database name must be lower-case letters, digits and _" >&2; exit 2; }
[ "$DB" != "restaurant_order" ] || { echo "seed_menu: refusing to touch the development database" >&2; exit 2; }
[ -x "$SERVER_BIN" ] || { echo "seed_menu: no server binary at $SERVER_BIN (build first)" >&2; exit 2; }
[ -f "$SEED_DIR/menu.json" ] || { echo "seed_menu: no menu.json in $SEED_DIR" >&2; exit 2; }
SEED_DIR=$(cd "$SEED_DIR" && pwd)

su_psql() { docker exec "$CONTAINER" psql -U "$SUPERUSER" -d postgres -v ON_ERROR_STOP=1 -q -t -A -c "$1"; }
db_psql() { docker exec "$CONTAINER" psql -U "$SUPERUSER" -d "$DB" -v ON_ERROR_STOP=1 -q -t -A -c "$1"; }

TMPCFG=$(mktemp --suffix=.toml)
PROOF_UPLOADS=""
cleanup() {
  rm -f "$TMPCFG"
  if [ "$PROOF" = "1" ]; then
    su_psql "DROP DATABASE IF EXISTS $DB" >/dev/null 2>&1 || true
    [ -n "$PROOF_UPLOADS" ] && rm -rf "$PROOF_UPLOADS"
  fi
}
trap cleanup EXIT

if [ "$PROOF" = "1" ]; then
  # The proof provisions its own scratch database and keeps
  # its photos in a scratch uploads directory.
  PROOF_UPLOADS=$(mktemp -d)
  PROVISION_CONFIG="$CONFIG_SRC" PROVISION_ENV_FILE="$ENV_FILE" SERVER_BIN="$SERVER_BIN" \
    "$ROOT/scripts/provision.sh" "$DB" | sed 's/^/  /'
elif [ "$(su_psql "SELECT count(*) FROM pg_database WHERE datname = '$DB'")" = "0" ]; then
  echo "seed_menu: database $DB does not exist; run scripts/provision.sh $DB first" >&2
  exit 2
fi

# The config with [database] name changed (and, for the
# proof, a scratch uploads_dir).
awk -v db="$DB" -v up="$PROOF_UPLOADS" '
  BEGIN { if (up != "") print "uploads_dir = \"" up "\"" }
  /^\[/ { section = $0 }
  up != "" && section == "" && /^uploads_dir *=/ { next }
  section == "[database]" && /^name *=/ { print "name = \"" db "\""; next }
  { print }
' "$CONFIG_SRC" > "$TMPCFG"

run_seed() { ( set -a && . "$ENV_FILE" && set +a && CONFIG_PATH="$TMPCFG" "$SERVER_BIN" --seed-menu "$SEED_DIR" ); }

echo "seed_menu: running $SERVER_BIN --seed-menu $SEED_DIR on $DB"
run_seed

if [ "$PROOF" = "1" ]; then
  echo "seed_menu: proof counts"
  FAIL=0
  check() { # label sql expected
    local got
    got=$(db_psql "$2")
    if [ "$got" = "$3" ]; then printf '  OK  %-30s %s\n' "$1" "$got"; else printf '  NG  %-30s %s (expected %s)\n' "$1" "$got" "$3"; FAIL=1; fi
  }
  check "categories" "SELECT count(*) FROM menu_categories WHERE NOT is_system" 11
  check "items" "SELECT count(*) FROM menu_items" 87
  check "visible items" "SELECT count(*) FROM menu_items WHERE is_active" 80
  check "hidden items at 0 yen" "SELECT count(*) FROM menu_items WHERE NOT is_active AND price_yen = 0" 7
  check "allergens all unticked" "SELECT count(*) FROM menu_items WHERE allergens_checked" 0
  check "no badges or diet tags" "SELECT count(*) FROM menu_items WHERE highlight <> '' OR diet_tags <> '{}'" 0
  check "food tax class" "SELECT count(*) FROM menu_items WHERE tax_class = 'reduced' AND tax_rate = 8" 87
  check "kitchen printer" "SELECT count(*) FROM menu_items WHERE printer_target = 'kitchen'" 87
  check "own photo per item" "SELECT count(DISTINCT image_path) FROM menu_items WHERE image_path LIKE '/assets/images/uploads/seed-%.jpg'" 87
  check "photo files" "SELECT $(find "$PROOF_UPLOADS" -maxdepth 1 -name 'seed-*.jpg' ! -name '*_*' | wc -l)" 87
  check "derivatives" "SELECT $(find "$PROOF_UPLOADS" -maxdepth 1 -name 'seed-*_thumb.jpg' | wc -l)" 87
  check "first category" "SELECT name_en FROM menu_categories WHERE NOT is_system ORDER BY display_order LIMIT 1" "Momo (Dumplings)"
  check "last category" "SELECT name_en FROM menu_categories WHERE NOT is_system ORDER BY display_order DESC LIMIT 1" "Extras & Naan"
  check "A SET price" "SELECT price_yen FROM menu_items WHERE name_en = 'A Set'" 950
  check "homepage sections" "SELECT count(*) FROM homepage_sections" 4
  check "section stories both languages" "SELECT count(*) FROM homepage_sections WHERE story <> '' AND story_en <> ''" 4

  BEFORE=$(db_psql "SELECT count(*), max(updated_at) FROM menu_items")
  SUMS=$(cd "$PROOF_UPLOADS" && sha256sum seed-* | sha256sum)
  echo "seed_menu: second run must change nothing"
  SECOND=$(run_seed)
  echo "$SECOND" | sed 's/^/  /'
  echo "$SECOND" | grep -q 'items created 0 (0 hidden until priced), already present 87' \
    && echo "$SECOND" | grep -q 'photo files written 0' \
    && echo "$SECOND" | grep -q 'homepage sections created 0' && echo "  OK  second run creates nothing" || { echo "  NG  second run"; FAIL=1; }
  [ "$(db_psql "SELECT count(*), max(updated_at) FROM menu_items")" = "$BEFORE" ] \
    && [ "$(cd "$PROOF_UPLOADS" && sha256sum seed-* | sha256sum)" = "$SUMS" ] \
    && echo "  OK  rows and photo files unchanged" || { echo "  NG  rows or files changed"; FAIL=1; }

  echo "seed_menu: an owner's edit survives, a deleted dish comes back"
  db_psql "UPDATE menu_items SET price_yen = 777, name = 'オーナー編集' WHERE name_en = 'Steam Momo (Veg)'" >/dev/null
  db_psql "DELETE FROM menu_items WHERE name_en = 'Garlic Naan'" >/dev/null
  db_psql "UPDATE homepage_sections SET story = 'オーナーの物語' WHERE category_id = (SELECT id FROM menu_categories WHERE name_en = 'Momo (Dumplings)' AND NOT is_system)" >/dev/null
  THIRD=$(run_seed)
  echo "$THIRD" | grep -q 'items created 1 (0 hidden until priced), already present 86' \
    && echo "  OK  only the deleted dish was re-created" || { echo "  NG  third run: $THIRD"; FAIL=1; }
  check "edit kept" "SELECT price_yen || ' ' || name FROM menu_items WHERE name_en = 'Steam Momo (Veg)'" "777 オーナー編集"
  check "deleted dish back" "SELECT count(*) FROM menu_items WHERE name_en = 'Garlic Naan'" 1
  check "section story edit kept" "SELECT s.story FROM homepage_sections s JOIN menu_categories c ON c.id = s.category_id WHERE c.name_en = 'Momo (Dumplings)'" "オーナーの物語"
  check "sections after third run" "SELECT count(*) FROM homepage_sections" 4
  [ "$FAIL" = "0" ] && echo "seed_menu: PROOF PASSED (scratch database and uploads dropped)" || { echo "seed_menu: PROOF FAILED" >&2; exit 1; }
fi
