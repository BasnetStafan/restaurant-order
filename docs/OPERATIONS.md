# TIMuRu operations: install, deploy, back up, restore

This is the runbook for one shop's installation on a Linux host (decision D1 of 2026-12-26: a VPS, with the printers polling over CloudPRNT; a shop-LAN host works the same way). Everything here is done as root unless it says otherwise. Development on the build machine is in the README. Setting up the VPS itself (panel, SSH, firewall, swap, PostgreSQL 16, the Cloudflare tunnel, the 1 GB profile) and the rehearsal record are in docs/DEPLOY_VPS.md.

## 1. Layout

| Path | What | Owner |
|---|---|---|
| `/opt/timuru/<release>/` | One unpacked release bundle per deploy (`bin/server`, `assets/`, `scripts/`, `deploy/`, `VERSION`) | root |
| `/opt/timuru/current` | Symlink to the live bundle | root |
| `/etc/timuru/config.toml` | Settings (from `config/config.production.toml.example`) | root, 0644 |
| `/etc/timuru/timuru.env` | Secrets and paths (from `deploy/timuru.env.example`) | root:timuru, 0640 |
| `/var/lib/timuru/uploads/` | Uploaded menu photos (`uploads_dir`) | timuru |
| `/var/log/timuru/` | Daily log files per surface (`log_dir`), pruned after `log_retention_days` | timuru |
| `/var/backups/timuru/` | Proven nightly dumps and photo archives | timuru |

The service runs as the unprivileged user `timuru`. The server listens on `127.0.0.1:3200`; a TLS reverse proxy (or tunnel) in front of it is the only way in. Read docs/HARDWARE.md "Reverse proxy and tunnel" before choosing one: it decides which client address the staff allowlist sees.

## 2. Install a new shop

1. **Packages:** PostgreSQL 16 or newer (server and client tools), `rsync`, `curl`, and a reverse proxy with TLS.
2. **User and directories:**
   ```sh
   useradd --system --home /var/lib/timuru --shell /usr/sbin/nologin timuru
   mkdir -p /opt/timuru /etc/timuru /var/lib/timuru/uploads /var/log/timuru /var/backups/timuru
   chown -R timuru:timuru /var/lib/timuru /var/log/timuru /var/backups/timuru
   ```
3. **Database roles and database.** Two roles: the schema owner, which runs migrations and backups, and the runtime role, which serves requests with least privilege. The owner needs `CREATEDB` (the backup proof restores into a scratch database) and `CREATEROLE` (every `--provision` creates the runtime role if it is missing and sets its password from `APP_DB_PASSWORD`). Let `--provision` create the runtime role: on PostgreSQL 16 a role created by someone else cannot have its password set by the owner.
   ```sh
   sudo -u postgres psql -c "CREATE ROLE timuru_owner LOGIN CREATEDB CREATEROLE PASSWORD '<owner password>'"
   sudo -u postgres psql -c "CREATE DATABASE timuru OWNER timuru_owner"
   ```
4. **Unpack the bundle** built by `scripts/build_release.sh` on the build machine:
   ```sh
   tar -C /opt/timuru -xzf timuru-<sha>.tar.gz
   ln -sfn /opt/timuru/timuru-<sha> /opt/timuru/current
   ```
5. **Settings:** copy `config/config.production.toml.example` to `/etc/timuru/config.toml` and edit every line marked `EDIT` (shop name, printer channels and MACs, `public_base_url`, `staff_allowed_ips`, database names). Copy `deploy/timuru.env.example` to `/etc/timuru/timuru.env` and fill in the passwords, `STAFF_EMAIL`/`STAFF_PASSWORD` for the owner account, and `PGPASSWORD` (the owner's password) for backups.
6. **Provision** the empty database (migrations, the runtime role, the owner account; the database ends with branch 1, its shop profile and printer settings, and nothing else):
   ```sh
   sudo -u timuru bash -c 'set -a; . /etc/timuru/timuru.env; set +a; /opt/timuru/current/bin/server --provision'
   ```
   It prints the migrations applied and `staff accounts 1, branches 1`. Then remove `STAFF_EMAIL` and `STAFF_PASSWORD` from the env file.

   To start with the shop's printed menu (11 categories, 87 dishes with their photos), seed it once:
   ```sh
   sudo -u timuru bash -c 'set -a; . /etc/timuru/timuru.env; set +a; /opt/timuru/current/bin/server --seed-menu /opt/timuru/current/seed/menu'
   ```
   It prints what it created. The seven curries arrive hidden at ¥0 until they are priced in admin, and every dish's allergen check is left for the owner. Running it again changes nothing: what exists is matched by English name and left alone.
7. **Services:**
   ```sh
   cp /opt/timuru/current/deploy/timuru.service /opt/timuru/current/deploy/timuru-backup.* /etc/systemd/system/
   systemctl daemon-reload
   systemctl enable --now timuru timuru-backup.timer
   curl -s -o /dev/null -w '%{http_code}\n' http://127.0.0.1:3200/healthz    # 200
   ```
8. **First backup, proven:** `systemctl start timuru-backup && journalctl -u timuru-backup -n 5` must end with `PROVEN`.
9. **Sign in** at `https://<public_base_url>/admin` with the owner account, set the shop profile, menu, tables and printers.

**Never** copy the development database to a shop: it holds suite fixture accounts whose passwords are in the repository. A shop always starts from step 6.

## 3. Deploy a new release

On the build machine: `scripts/build_release.sh` → `dist/timuru-<sha>.tar.gz`. A bundle named `-dirty` was built from uncommitted changes; deploy only committed builds to a shop.

On the host:
```sh
tar -C /tmp -xzf timuru-<sha>.tar.gz
/tmp/timuru-<sha>/scripts/deploy.sh /tmp/timuru-<sha>
```
The script takes a proven backup, provisions (applies migrations), switches `/opt/timuru/current`, restarts the service and waits for `/healthz`. It stops before migrating when the backup is not proven, and prints the rollback steps when the health check fails. It never deletes an installed release: when the bundle's name is already taken, the new build goes in beside it as `<name>.<timestamp>`. Remove old releases by hand, never the one `current` points to. Rehearse with `DEPLOY_DRY_RUN=1`, which takes the backup for real and prints the remaining steps.

The production server **never migrates at boot**: started with a pending migration it refuses, naming it. That is deliberate: migrations only arrive through `deploy.sh`, after a backup.

## 4. Backups

`timuru-backup.timer` runs `scripts/backup_db.sh` nightly at 03:30 (and at the next boot if the host was off). Each run:

1. dumps the database to `/var/backups/timuru/timuru-<timestamp>.sql`;
2. archives `/var/lib/timuru/uploads` beside it (`…-uploads.tar.gz`);
3. restores the dump into a scratch database and compares every table's row count with the live database as it was at the moment of the dump, so a backup can run while the shop is open; only a match prints `PROVEN`;
4. after PROVEN only: deletes dumps and archives older than `BACKUP_RETENTION_DAYS`, then copies the new pair to `BACKUP_COPY_TO`.

Check it: `systemctl list-timers timuru-backup.timer` and `journalctl -u timuru-backup -n 20`. A failed unit means **the last backup is not proven**: fix it the same day.

Set `BACKUP_COPY_TO` to another machine (an `rsync` target the `timuru` user reaches with a key). A backup that lives only on the server does not survive losing the server.

## 5. Restore

Use this after data loss, a bad migration, or a move to a new host. Restoring replaces the database: everything after the dump's timestamp is lost, so take a fresh dump of the broken database first if it still opens.

1. **Stop the app:** `systemctl stop timuru`.
2. **Keep what is there** (when the database still opens): `sudo -u timuru bash -c 'set -a; . /etc/timuru/timuru.env; set +a; BACKUP_DEST_DIR=/var/backups/timuru/pre-restore /opt/timuru/current/scripts/backup_db.sh'` (if it cannot be proven, keep the dump anyway).
3. **Recreate the database from the chosen dump:**
   ```sh
   sudo -u postgres psql -c "DROP DATABASE timuru"
   sudo -u postgres psql -c "CREATE DATABASE timuru OWNER timuru_owner"
   sudo -u postgres psql -d timuru -v ON_ERROR_STOP=1 -f /var/backups/timuru/timuru-<timestamp>.sql
   ```
   A dump from an installation that still had the stand-in role `restaurant_app` names it, and stops with `role "restaurant_app" does not exist` on a server without it. Create it for the restore (`CREATE ROLE restaurant_app`), then remove it as below.
4. **Photos:** `tar -C /var/lib/timuru/uploads -xzf /var/backups/timuru/timuru-<timestamp>-uploads.tar.gz && chown -R timuru:timuru /var/lib/timuru/uploads`.
5. **Match the release to the schema.** The dump carries its migration history. Start the release that wrote it. If you restored an older dump under a newer release, run that release's `--provision` (it applies the missing migrations). A release older than the dump cannot start on it.
6. **Start and check:** `systemctl start timuru`, `/healthz` answers 200, sign in, open today's orders and the register.
7. **Prove the restore:** run a backup (`systemctl start timuru-backup`); it must print PROVEN.

Practise this on a scratch database once per quarter: `scripts/backup_db.sh` already restores every dump into a scratch database, but only a full restore also proves the photos and the release match.

**Removing the stand-in role `restaurant_app`.** Releases before 2026-12-28 needed a role of that name to provision. Nothing uses it when `app_user` is another name (check `/etc/timuru/config.toml` first). It has to lose its rights before it can be dropped:
```sh
sudo -u postgres psql -d timuru -c "REVOKE ALL ON refunds, refund_items FROM restaurant_app"
sudo -u postgres psql -c "DROP ROLE restaurant_app"
```
Take a new backup straight after: older dumps still name the role. Keep the role while a rollback to an older release may still need to provision a new database.

## 6. Everyday checks

| What | How |
|---|---|
| App up | `systemctl status timuru`; `/healthz` = 200 |
| Errors | `journalctl -u timuru -n 100`; files in `/var/log/timuru/` (`staff_app.log.*`, `customer_app.log.*`, `printer_app.log.*`) |
| Last backup | `journalctl -u timuru-backup -n 5` ends with PROVEN |
| Printers | Admin > Printers shows each station; failed jobs appear on the orders board |
| Disk | `df -h /var/backups /var/log /var/lib/timuru` |

The service restarts the app on any exit. Five failed starts within two minutes stop the retries (a refused start, such as a bad setting or a pending migration, would otherwise loop); `systemctl status timuru` then shows the reason, and `systemctl restart timuru` tries again after the fix.

## 7. Settings that matter in production

The production gate refuses to start, naming each problem, on: a staff allowlist wider than /8 (IPv4) or /32 (IPv6), the full wildcards `0.0.0.0/0` and `::/0` excepted (each opens one address family; list both, or staff on the other one get a 404); `cookie_secure = false`; a loopback `public_base_url`; a relative `log_dir`; an unset or relative `uploads_dir`; an unset, relative or missing `ASSETS_DIR`; Square settings without `SQUARE_PAYMENTS_APPROVED=1` (Square ships off, decision D4); `SQUARE_API_BASE`; and any pending migration.

Runtime sizing: `worker_stack_mib` (default 8) and `db_max_connections` (default 15).
