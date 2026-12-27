#!/usr/bin/env bash
# Put the shop's own domain in front of TIMuRu on a server that runs
# Caddy. Run as root ON THE SERVER, after the domain's DNS points here:
#
#   sudo SERVER_IP=<public IPv4> ./switch_domain.sh <domain>
#   DRY_RUN=1 ... only checks DNS and prints what would be added.
#
# It adds the domain to the Caddyfile (existing sites are untouched, so
# the old address keeps working), waits for a valid certificate, then
# sets public_base_url and restarts the app. Any failure restores both
# files. Safe to run again.
set -Eeuo pipefail

DOMAIN="${1:-}"
SERVER_IP="${SERVER_IP:-}"
CADDYFILE="${CADDYFILE:-/etc/caddy/Caddyfile}"
APP_CONFIG="${APP_CONFIG:-/etc/timuru/config.toml}"
UPSTREAM="${UPSTREAM:-127.0.0.1:3200}"
CERT_WAIT_SECS="${CERT_WAIT_SECS:-120}"
BEGIN='# BEGIN timuru shop domain (switch_domain.sh)'
END='# END timuru shop domain'

die() { echo "ERROR: $*" >&2; exit 1; }

[[ "$DOMAIN" =~ ^([a-z0-9]([a-z0-9-]*[a-z0-9])?\.)+[a-z]{2,}$ ]] \
  || die "usage: SERVER_IP=<public IPv4> $0 <domain>   (lower case, no https://)"
[[ "$SERVER_IP" =~ ^[0-9]+(\.[0-9]+){3}$ ]] || die "set SERVER_IP to this server's public IPv4"

# Every address of a name must be this server; prints them.
addresses() { getent ahosts "$1" | awk '{print $1}' | sort -u || true; }

found="$(addresses "$DOMAIN")"
[[ "$found" == "$SERVER_IP" ]] || die "$DOMAIN must resolve to $SERVER_IP only; it gives: ${found:-nothing yet}. Fix the DNS records (or wait for them) and run this again. Nothing was changed."

block="$BEGIN
$DOMAIN {
	reverse_proxy $UPSTREAM {
		header_up X-Forwarded-For {remote_host}
	}
}"
if [[ "$(addresses "www.$DOMAIN")" == "$SERVER_IP" ]]; then
  block+="
www.$DOMAIN {
	redir https://$DOMAIN{uri} permanent
}"
else
  echo "Note: www.$DOMAIN does not point here, so it is left out."
fi
block+="
$END"

if [[ "${DRY_RUN:-0}" == 1 ]]; then
  printf 'DNS is right. Would add to %s:\n\n%s\n\nand set public_base_url = "https://%s" in %s\n' \
    "$CADDYFILE" "$block" "$DOMAIN" "$APP_CONFIG"
  exit 0
fi

[[ -w "$CADDYFILE" && -w "$APP_CONFIG" ]] || die "cannot write $CADDYFILE and $APP_CONFIG (run as root)"
[[ "$(grep -c '^public_base_url *= *"' "$APP_CONFIG")" == 1 ]] \
  || die "expected exactly one public_base_url line in $APP_CONFIG"

stamp="$(date +%Y%m%d-%H%M%S)"
caddy_bak="$CADDYFILE.bak-$stamp"
app_bak="$APP_CONFIG.bak-$stamp"
cp -p "$CADDYFILE" "$caddy_bak"      # keeps the mode: it may hold secrets
cp -p "$APP_CONFIG" "$app_bak"
app_touched=0

rollback() {
  trap - ERR INT TERM
  echo "FAILED: restoring the previous settings" >&2
  cat "$caddy_bak" > "$CADDYFILE"
  systemctl reload caddy || echo "WARNING: caddy reload failed; check: systemctl status caddy" >&2
  if [[ $app_touched == 1 ]]; then
    cat "$app_bak" > "$APP_CONFIG"
    systemctl restart timuru || echo "WARNING: timuru restart failed; check: systemctl status timuru" >&2
  fi
  exit 1
}
trap rollback ERR INT TERM

# 1. Caddy: drop this script's earlier block, append the new one.
# Writing through cat keeps the file's owner and mode.
kept="$(awk -v b="$BEGIN" -v e="$END" '$0==b{skip=1} !skip{print} $0==e{skip=0}' "$caddy_bak")"
printf '%s\n\n%s\n' "$kept" "$block" > "$CADDYFILE"
caddy adapt --config "$CADDYFILE" --adapter caddyfile > /dev/null
systemctl reload caddy

# 2. Wait until the app answers over HTTPS with a trusted certificate.
echo "Waiting for the certificate (up to ${CERT_WAIT_SECS}s)..."
healthy() {
  curl -fsS -o /dev/null -m 10 --resolve "$DOMAIN:443:127.0.0.1" "https://$DOMAIN/healthz" 2>/dev/null
}
wait_healthy() {
  local deadline=$((SECONDS + $1))
  until healthy; do
    if ((SECONDS >= deadline)); then return 1; fi
    sleep 2
  done
}
wait_healthy "$CERT_WAIT_SECS"

# 3. The app's own address.
app_touched=1
sed "s|^public_base_url *= *\"[^\"]*\"|public_base_url = \"https://$DOMAIN\"|" "$app_bak" > "$APP_CONFIG"
systemctl restart timuru
wait_healthy 40

trap - ERR INT TERM
echo "DONE: https://$DOMAIN is live. The old address still works."
echo "Backups: $caddy_bak  $app_bak"
