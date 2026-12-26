# Design: Phase 2 operable release

## Runtime

- `server/src/main.rs` drops `#[tokio::main]` for an explicit multi-thread runtime builder: `thread_stack_size(CONFIG.worker_stack_mib * 1 MiB)`. The value is clamped to 2..=64 MiB so a typo cannot make the runtime unusable. `CONFIG` loads before the runtime starts (it is a `LazyLock`), which is fine: the config reader is synchronous.
- `app::db::pool_options()` reads `CONFIG.db_max_connections` (default 15, clamped 2..=100).
- Argument parsing stays dependency-free: `std::env::args()` with `--provision` and `--help`. An unknown flag is an error.

## Migrations and provision mode

- `app::db::init_pool()` splits into `migrate_and_prepare(owner_pool)` and the runtime pool. A new `MigrationPolicy` enum decides: `Apply` (dev boot, provision) or `RefusePending` (production boot).
- Pending detection compares `sqlx::migrate!()`'s embedded migrations against `_sqlx_migrations` (applied, successful versions). A missing `_sqlx_migrations` table counts every migration as pending. Checksum mismatches stay sqlx's own error on apply.
- In `RefusePending`, a non-empty pending list returns an error naming the versions and descriptions. The server prints it and exits 1.
- `--provision`: `validate_environment()`, then `init_pool(Apply)`, `bootstrap_staff`, a summary on stdout (migrations applied now, staff count, branch count) and `exit(0)`. Logging goes to the console only, so provisioning a fresh host creates no log files under a wrong directory.

## Production gate

`configuration::production_problems` gains `log_dir` must be absolute and `uploads_dir` must be set and absolute. `ASSETS_DIR` is an environment value, so the server checks it in `validate_environment()` when `CONFIG.is_production()`: set, absolute, and an existing directory. Each problem is named; all are reported at once.

## Bundle and service files

- `scripts/build_release.sh`: `cargo build --release -p server`, then `dist/timuru-<git short sha>/` with `bin/server`, `assets/` (copy of `views/assets` without `images/uploads`), `config/config.production.toml.example`, `deploy/` (units and env example), `scripts/backup_db.sh`, `scripts/deploy.sh` and `OPERATIONS.md`. Templates are compiled into the binary (Askama) and migrations are embedded, so neither is copied.
- `deploy/timuru.service`: `Restart=always`, `RestartSec=3`, `EnvironmentFile=/etc/timuru/timuru.env`, `Environment=CONFIG_PATH=/etc/timuru/config.toml ASSETS_DIR=/opt/timuru/current/assets`, `User=timuru`, `WorkingDirectory=/var/lib/timuru`, plus basic hardening (`NoNewPrivileges`, `ProtectSystem=full`, `ReadWritePaths` for the log and upload dirs).
- `deploy/timuru-backup.service` + `.timer`: nightly at 03:30 local time, `Persistent=true`, running `backup_db.sh` with the production env.

## Backup script

The script keeps its current defaults (docker container `agentic-db`, user `agentic`, database `restaurant_order`, destination `~/backups/restaurant-order`). New environment settings:

- `BACKUP_PSQL_MODE=docker|local` (local uses `pg_dump`/`psql` on the PATH with `PGHOST`/`PGUSER`/`PGPASSWORD`).
- `BACKUP_DB_NAME`, `BACKUP_DEST_DIR`, `BACKUP_CONTAINER`, `BACKUP_DB_USER`.
- `BACKUP_UPLOADS_DIR`: when set, `tar` of it next to the dump (`<name>-<ts>-uploads.tar.gz`).
- `BACKUP_RETENTION_DAYS`: after PROVEN, delete `<db>-*.sql` and their upload archives older than N days, in the destination only.
- `BACKUP_COPY_TO`: after PROVEN, `rsync`/`scp` target for the dump and archive. A failed copy is a non-zero exit after the proof line, so the timer shows failure.

## Deploy script

`scripts/deploy.sh <bundle-dir>`: (1) proven backup, else stop; (2) `bin/server --provision` from the new bundle with the production env; (3) switch `/opt/timuru/current` to the new bundle, keeping the previous one; (4) `systemctl restart timuru`; (5) poll `/healthz` for 30 s; on failure print the rollback commands (link back, restore the dump if a migration ran). It takes paths from environment settings with production defaults, so the dev machine can dry-run it with `DEPLOY_DRY_RUN=1`.

## Provision script and fixture hygiene

- `scripts/provision.sh <dbname> [--proof]` (dev path, container `agentic-db`): `CREATE DATABASE <dbname> OWNER restaurant`, a temporary config copy with `[database] name` replaced, then `server --provision` with the dev env. `--proof` uses a scratch name, checks the counts with SQL and drops it. Production provisioning is documented in OPERATIONS.md with plain `psql` commands; the script's server step is the same.
- `scripts/cleanup_fixtures.sql` gets a final section: `UPDATE staff SET is_active = false` where email ends in `@example.com` and carries a run stamp, excluding id 1; and the same for `branches` by name with `id <> 1`. The stamp is a run of six or more digits (some suites stamp the time only, `HHMMSS`); no real account or branch name carries one. Sessions need no cleanup: every request re-checks `is_active`, so a deactivated account's cookie stops working at once. The comment that staff and branches are never touched is updated.

## Backups before data changes

No migration. The only data change is the deactivation inside `cleanup_fixtures.sh`, which already runs `backup_db.sh` and aborts unless it reports PROVEN.
