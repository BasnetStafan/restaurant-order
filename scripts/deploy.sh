#!/bin/bash
# deploy.sh — install a TIMuRu release bundle on a production host
# (release audit B6, WORKBOOK_OPERABLE_RELEASE OR-12/OR-13).
#
#   sudo scripts/deploy.sh /path/to/timuru-<sha>      (an unpacked bundle)
#
# Order, each step only after the previous one succeeded:
#   1. proven backup        (scripts/backup_db.sh must print PROVEN)
#   2. provision            (bin/server --provision: migrations + role)
#   3. switch               (/opt/timuru/current -> the new bundle;
#                            nothing already installed is deleted: a
#                            bundle whose name is taken goes in beside
#                            it as <name>.<timestamp>)
#   4. restart              (systemctl restart timuru)
#   5. health check         (/healthz answers 200 within 30 s)
# The production server never migrates at boot, so step 2 is the
# only way a migration reaches the database, and it always runs
# after a proven backup. On a failure the script stops and prints
# the rollback steps.
#
# Settings (environment variables, production defaults):
#   DEPLOY_ROOT         /opt/timuru
#   DEPLOY_ENV_FILE     /etc/timuru/timuru.env
#   DEPLOY_SERVICE      timuru
#   DEPLOY_HEALTH_URL   http://127.0.0.1:3200/healthz
#   DEPLOY_BACKUP_CMD   <bundle>/scripts/backup_db.sh
#   DEPLOY_DRY_RUN=1    run the backup step for real (it only reads
#                       the database), print every later step
#                       instead of running it
set -euo pipefail

BUNDLE=${1:-}
[ -n "$BUNDLE" ] && [ -d "$BUNDLE" ] || { sed -n '2,6p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
# The real directory, never a symlink: deploying through
# $ROOT_DIR/current would otherwise point current at itself.
BUNDLE=$(cd "$BUNDLE" && pwd -P)
NAME=$(basename "$BUNDLE")
ROOT_DIR=${DEPLOY_ROOT:-/opt/timuru}
ENV_FILE=${DEPLOY_ENV_FILE:-/etc/timuru/timuru.env}
SERVICE=${DEPLOY_SERVICE:-timuru}
HEALTH_URL=${DEPLOY_HEALTH_URL:-http://127.0.0.1:3200/healthz}
BACKUP_CMD=${DEPLOY_BACKUP_CMD:-$BUNDLE/scripts/backup_db.sh}
DRY=${DEPLOY_DRY_RUN:-0}
LOG=$(mktemp)
trap 'rm -f "$LOG"' EXIT

step() { echo; echo "== deploy: $*"; }
run() { # command... (printed instead of run in a dry run)
  if [ "$DRY" = "1" ]; then echo "   [dry run] $*"; else "$@"; fi
}
stop() { echo "deploy: STOPPED: $*" >&2; exit 1; }

for f in bin/server assets VERSION; do
  [ -e "$BUNDLE/$f" ] || stop "$BUNDLE is not a release bundle (missing $f)"
done
if [ "$DRY" != "1" ]; then
  [ -r "$ENV_FILE" ] || stop "cannot read $ENV_FILE"
  set -a; . "$ENV_FILE"; set +a
fi
echo "deploy: bundle $NAME ($(head -1 "$BUNDLE/VERSION"))"

step "1/5 proven backup"
if ! "$BACKUP_CMD" 2>&1 | tee "$LOG"; then
  stop "the backup failed; nothing was migrated or installed, the running service is untouched"
fi
grep -q 'backup_db: PROVEN' "$LOG" || stop "the backup did not report PROVEN; nothing was migrated or installed"
DUMP=$(sed -n 's/^backup_db: PROVEN — \(.*\) restores cleanly.*/\1/p' "$LOG" | tail -1)
echo "deploy: backup $DUMP"

step "2/5 provision (migrations, runtime role)"
APPLIED=0
if [ "$DRY" = "1" ]; then
  echo "   [dry run] $BUNDLE/bin/server --provision"
else
  "$BUNDLE/bin/server" --provision | tee "$LOG" || {
    echo "deploy: provision failed. The running service still runs the previous release." >&2
    echo "deploy: if a migration was half-applied, restore $DUMP (docs/OPERATIONS.md, Restore)." >&2
    exit 1
  }
  APPLIED=$(sed -n 's/^provision: \([0-9]*\) migration(s) applied now/\1/p' "$LOG")
fi

step "3/5 switch $ROOT_DIR/current to $NAME"
PREVIOUS=$(readlink -f "$ROOT_DIR/current" 2>/dev/null || true)
TARGET=$ROOT_DIR/$NAME
if ! [ "$BUNDLE" -ef "$TARGET" ]; then
  # The name may belong to the running release (every -dirty build
  # of one commit shares it), and a rollback needs that one intact.
  if [ -e "$TARGET" ]; then
    TARGET=$ROOT_DIR/$NAME.$(date +%Y%m%d-%H%M%S)
    [ ! -e "$TARGET" ] || stop "$TARGET already exists; run the deploy again"
    echo "deploy: $NAME is already installed; installing this build as $(basename "$TARGET")"
  fi
  run cp -a "$BUNDLE" "$TARGET"
fi
run ln -sfn "$TARGET" "$ROOT_DIR/current.new"
run mv -T "$ROOT_DIR/current.new" "$ROOT_DIR/current"

step "4/5 restart $SERVICE"
run systemctl restart "$SERVICE"

step "5/5 health check $HEALTH_URL"
if [ "$DRY" = "1" ]; then
  echo "   [dry run] poll $HEALTH_URL for 30 s"
  echo; echo "deploy: dry run complete (backup $DUMP)"
  exit 0
fi
for _ in $(seq 1 30); do
  if [ "$(curl -s -o /dev/null -w '%{http_code}' "$HEALTH_URL")" = "200" ]; then
    echo "deploy: DONE — $(basename "$TARGET") is live (previous: ${PREVIOUS:-none}, backup: $DUMP)"
    exit 0
  fi
  sleep 1
done

echo "deploy: FAILED — $HEALTH_URL did not answer 200 within 30 s" >&2
echo "deploy: see: journalctl -u $SERVICE -n 50" >&2
echo "deploy: rollback:" >&2
if [ "${APPLIED:-0}" != "0" ]; then
  echo "  $APPLIED migration(s) ran, and the previous release cannot start on a schema with" >&2
  echo "  migrations it does not know. First stop $SERVICE and restore $DUMP" >&2
  echo "  (docs/OPERATIONS.md, Restore); then:" >&2
fi
if [ -n "$PREVIOUS" ] && [ "$PREVIOUS" -ef "$TARGET" ]; then
  echo "  $NAME was already the live release, so there is no earlier one to switch back to;" >&2
  echo "  the releases installed are in $ROOT_DIR" >&2
elif [ -n "$PREVIOUS" ]; then
  echo "  ln -sfn $PREVIOUS $ROOT_DIR/current && systemctl restart $SERVICE" >&2
fi
exit 1
