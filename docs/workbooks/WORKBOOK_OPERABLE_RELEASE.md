# Workbook: phase 2 operable release (release audit B6, B7)

OpenSpec change: `openspec/changes/phase-2-operable-release/`. Decisions taken overnight are in `docs/AUTONOMOUS_DECISIONS_2026-12-26.md` (D9–D12).

## 1. Expected results

| Case | Spec scenario | Expected |
|---|---|---|
| OR-01 | Bundle runs away from the source tree | `scripts/build_release.sh` makes `dist/timuru-<sha>/`. Copied to a temp directory and started on a spare port with `CONFIG_PATH`, `ASSETS_DIR`, an absolute `log_dir` and `uploads_dir`: `/healthz` answers 200, a guest page answers 200, `/assets/css/design.css` answers 200, an existing uploaded photo answers 200, and log files appear in the given `log_dir`, none under the repo |
| OR-02 | Defaults apply | Unit tests: unset → 8 MiB and 15; clamps 1 → 2, 999 → 64 MiB; pool 0 → 2, 1000 → 100 |
| OR-03 | Fresh database | `server --provision` on an empty database: exit 0, every migration recorded, 1 active staff account holding all permissions, 1 branch, 1 shop profile, 1 printer-settings row, 0 menu items, 0 tables, 0 orders, nothing listening |
| OR-04 | Already provisioned | A second `--provision`: exit 0, "0 migrations applied", staff count unchanged |
| OR-05 | Pending migration in production | A production-mode start against a database missing its latest migration: exit non-zero, the message names the migration version and the deploy script; `_sqlx_migrations` unchanged |
| OR-06 | Relative paths in production | Unit test: `log_dir = "logs"`, no `uploads_dir` → both named. Server check: `ASSETS_DIR` unset in production → named |
| OR-07 | Crash restart | `deploy/timuru.service` has `Restart=always`, `RestartSec=3`, an `EnvironmentFile`, and `CONFIG_PATH`/`ASSETS_DIR`; `systemd-analyze verify` passes where available (no system install on the dev machine) |
| OR-08 | Retention after proof | A backup with `BACKUP_RETENTION_DAYS=14` into a scratch destination holding a dump and archive dated 20 days ago: PROVEN, then the old pair is deleted, the new pair stays |
| OR-09 | Failed proof keeps old backups | A forced restore failure: BACKUP NOT PROVEN, non-zero exit, the aged dump still present |
| OR-10 | Uploads archive | With `BACKUP_UPLOADS_DIR` set, `tar -tzf` of the archive lists the uploaded photos |
| OR-11 | Default backup unchanged | `scripts/backup_db.sh` with no new settings prints PROVEN, writes to `~/backups/restaurant-order/` and deletes nothing |
| OR-12 | Unproven backup stops the deploy | `DEPLOY_DRY_RUN=1` with a forced backup failure: stops before provisioning, prints why |
| OR-13 | Deploy order | `DEPLOY_DRY_RUN=1` normal run prints backup → provision → switch → restart → health check in that order |
| OR-14 | Provision proof | `scripts/provision.sh --proof` prints staff 1, branches 1, menu items 0, tables 0, orders 0, printer settings 1, shop profiles 1, then drops the scratch database |
| OR-15 | Cleanup after a battery | After `scripts/cleanup_fixtures.sh`: 0 active run-stamped staff and branches; staff 1 and 601–604 active; branch 1 active; showcase 43 items, 18 tables |
| OR-16 | Env coverage | Every `env::var` name read by the code appears in `.env.example` (commented where optional) |
| OR-17 | Regression | `scripts/check.sh` passes; tamper, rbac, branches and staff suites standalone 0 failed |

### Deploy blockers (added 2026-12-28)

| Case | Scenario | Expected |
|---|---|---|
| OR-18 | Clean server, own role names | On a new PostgreSQL 16 server holding only `timuru_owner` (`CREATEDB CREATEROLE`), `--provision` with `app_user = "timuru_app"`: exit 0, every migration recorded, no `restaurant_app` role created; a second run applies 0 |
| OR-19 | Databases that already ran migration 61 | They start unchanged: the migration file and its checksum stay as recorded, and a database provisioned by the new build records the same checksum as the old ones. The runtime role's rights on `refunds` and `refund_items` are read and add only, as before |
| OR-19b | Production's stand-in `restaurant_app` role | After its rights are revoked the role can be dropped; the app then starts, `--provision` applies 0, and a new dump restores on a server without the role |
| OR-20 | New release name | `deploy.sh` installs it under its own name and it goes live |
| OR-21 | A second build with the live release's name | It goes live beside the running release, whose files stay as they were until and after the switch |
| OR-22 | That build fails its health check | The printed rollback brings the earlier build back |
| OR-23 | Deploying the live release itself | No file changes; on a failed health check the script says there is no earlier release instead of printing a rollback to the same one |
| OR-24 | OR-23 through a symlinked install root | The bundle survives |
| OR-25 | Backup while rows are being written | PROVEN, in docker and local mode: the live counts come from the same snapshot as the dump |
| OR-26 | A dump that lost a row | Still BACKUP NOT PROVEN, naming the table; no open transaction or scratch database is left behind |
| OR-27 | The database cannot be reached | BACKUP NOT PROVEN with a non-zero exit; no dump file is left |

## 2. Baseline

| Item | Value |
|---|---|
| Phase-1 end tree | `aea6d7631c03f303c920fdf15aeeea34adef13db` (`~/backups/restaurant-order/phase-trees.txt`) |
| Active fixture accounts | 637 active `@example.com` staff with run stamps or suite prefixes (248 with `register_admin`); 165 active run-stamped branches |

## 3. Outcomes (2026-12-26)

| Case | Result | Evidence |
|---|---|---|
| OR-01 | PASS | dist/timuru-a337380-dirty.tar.gz (12 MB): bin, assets (no uploads), config template, deploy units, backup/deploy scripts, OPERATIONS.md, VERSION. Unpacked under the scratchpad, started from cwd /tmp on :3291 (dev env, dev DB): /healthz, /, /takeout, /assets/css/design.css and an uploaded photo all 200; logs only in the given log_dir. The production template (MACs filled) loads and passes the gate (stops at the database login, as expected); with blank MACs the gate names them |
| OR-02 | PASS | config tests worker_stack_clamps (stack + pool clamps); dev boot shows 29 worker stacks of 8 MiB in /proc maps |
| OR-03 | PASS | provision.sh --proof: 65 migrations applied, staff 1 (holds settings), branches 1, menu items 0, tables 0, orders 0, printer settings 1, shop profiles 1, scratch DB dropped |
| OR-04 | PASS | same proof: second --provision "0 migration(s) applied now", staff 1 |
| OR-05 | PASS | production start on a provisioned scratch DB with 20261114000065 deleted from _sqlx_migrations: exit 1, message names "20261114000065 branch printer settings backfill" and scripts/deploy.sh; row still absent after; no listener on 3290 |
| OR-06 | PASS | config test production_gate_paths, server test production_assets_dir_rules; runtime: relative log_dir + no uploads_dir → both named, refused; ASSETS_DIR unset → named, exit 1 |
| OR-07 | PASS | systemd-analyze verify clean for timuru.service, timuru-backup.service, timuru-backup.timer (after moving StartLimit* into [Unit]); Restart=always, RestartSec=3, EnvironmentFile, CONFIG_PATH, ASSETS_DIR present. Not installed on this machine (no live crash test) |
| OR-08 | PASS | scratch destination with a 20-day dump + archive, a 5-day dump, another database's 20-day dump and a notes file; BACKUP_RETENTION_DAYS=14: PROVEN, then only this database's 20-day pair deleted; the 5-day dump, the other database's dump and the notes file stay |
| OR-09 | PASS | BACKUP_DB_USER=restaurant (no CREATEDB): "could not create the scratch database", BACKUP NOT PROVEN, exit 1, the aged dump not deleted |
| OR-10 | PASS | archive lists 129 photo files (+ root entry) = 129 files in the uploads dir |
| OR-11 | PASS | default run: PROVEN into ~/backups/restaurant-order/, nothing deleted |
| OR-12 | PASS | DEPLOY_DRY_RUN=1 DEPLOY_BACKUP_CMD=false: "STOPPED: the backup failed; nothing was migrated or installed", exit 1; DEPLOY_BACKUP_CMD=true (exit 0, no PROVEN): "did not report PROVEN", exit 1, provision never reached |
| OR-13 | PASS | DEPLOY_DRY_RUN=1: real backup PROVEN, then provision → switch (copy, link, atomic mv) → restart → health check printed in order, exit 0 |
| OR-14 | PASS | provision.sh --proof prints PROOF PASSED |
| OR-15 | PASS | cleanup_fixtures.sh (backup PROVEN first): 631 fixture accounts and 165 fixture branches deactivated; active now: 6 staff (1, 601–604, 676) and 1 branch; showcase 43 items, 18 tables. Note: 676 "PW Staff pw5 edited" carries no stamp and stays active (flagged for the owner) |
| OR-16 | PASS | all 20 environment variables the code reads (plus RUST_LOG) appear in .env.example |
| OR-17 | PASS | `scripts/check.sh` ALL CHECKS PASSED (175 app + 12 configuration + 2 server tests); suites standalone: tamper 107, rbac 153, branches 54, staff 36, all 0 failed; cleanup after: 9 accounts and 1 branch from the run deactivated, showcase 43 items / 18 tables, admin language ja, branch 1 printer row still the stub |

Notes:

- Backups taken during this phase (all PROVEN): `restaurant_order-20261226-003806.sql` (OR-11), `-004206.sql` and `-004835.sql` (cleanup runs), `-004314.sql` (deploy dry run), all in `~/backups/restaurant-order/`.
- The spec's §2.5 now describes the hosted (VPS) installation with CloudPRNT printers, and §16 drops "cloud-hosted server" from out of scope, per decisions D1/D2 (docs/AUTONOMOUS_DECISIONS_2026-12-26.md).
- Follow-up, not built: run the HTTP suites in CI against a throwaway database (the suites need a base URL and database name setting first).
- A previous release cannot start on a schema with migrations it does not know (sqlx refuses unknown applied versions), so a rollback after a migrating deploy restores the backup first; `deploy.sh` and OPERATIONS.md say so.

## 4. Deploy blockers (2026-12-28) — outcome

| Case | Result | Evidence |
|---|---|---|
| OR-18 | Pass | A new PostgreSQL 16 server with only `timuru_owner`. Before: `role "restaurant_app" does not exist`, stopped after 60 migrations. After: 73 applied, second run 0, roles `timuru_owner` and `timuru_app` only |
| OR-19 | Pass | A database provisioned by the old build starts on the new one with 0 migrations to apply; both record checksum `4cd6bd90…`; `timuru_app` holds SELECT and INSERT on both refund tables. The development database starts too. Unit tests pin the checksum and refuse a grant in any migration that runs |
| OR-19b | Pass | DROP is refused until the rights are revoked; then the app starts, provision applies 0 and the backup is PROVEN. A dump taken after the drop restores without the role; one taken before it does not (OPERATIONS §5) |
| OR-20…OR-27 | Pass | `scripts/test_release_tools.sh`, 10 checks. The old scripts fail OR-21…OR-25 |

- **Migration 61.** Its SQL runs as a no-op and the file is untouched, so its checksum holds everywhere. Editing the file would have stopped every existing database from starting. Its grants had no effect: the start-up step revokes and re-grants the runtime role's rights after the migrations.
- **Disk use.** `deploy.sh` never deletes a release, so old ones are removed by hand (OPERATIONS §3).
