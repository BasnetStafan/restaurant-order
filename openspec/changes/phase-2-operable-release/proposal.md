# Proposal: Phase 2 operable release

## Why

The release audit of 2026-12-25 (blockers B6 and B7) found that the app cannot be run as a product. It runs as a debug `cargo run` build with 2 MiB worker stacks and a history of stack overflows. Nothing restarts it after a crash. Asset, upload and log paths resolve against the build machine's source tree. Migrations run at boot with no backup taken first. Backups are manual, tied to the dev container, keep no retention and skip uploaded photos. And the only database is full of suite residue: about 640 active fixture staff accounts (about 250 with `register_admin`, passwords readable in the suite scripts) and about 165 active fixture branches. Phase 2 makes a release buildable, installable, restartable, backed up and recoverable, and gives a clean database to run it on.

## What Changes

**Build and run**
- A release bundle script builds the optimised binary and assembles it with the static assets, a production config template and the service files, ready to copy to a host.
- The worker thread stack size (default 8 MiB) and the database pool size (default 15) become config settings. Today they are the 2 MiB runtime default and a constant.
- `server --provision` applies pending migrations, prepares the runtime role, creates the owner account from `STAFF_EMAIL`/`STAFF_PASSWORD` when the staff table is empty, prints what it did and exits without serving.

**Production gate (refuses to boot in `environment = "production"`)**
- `log_dir` that is not an absolute path.
- `uploads_dir` that is unset or not absolute.
- `ASSETS_DIR` that is unset or not absolute.
- Pending migrations. Production never migrates at boot: migrations run through `--provision`, which the deploy script calls only after a proven backup. **BREAKING** for a production host started the old way; dev is unchanged and still migrates at boot.

**Service, deploy, backup and restore**
- systemd units: the app service (restart always, explicit paths, env file) and a nightly backup service plus timer.
- A deploy script: proven backup, `--provision`, install, restart, health check, with the rollback steps printed on failure.
- `scripts/backup_db.sh` keeps its proof (scratch restore plus per-table counts) and gains: settings by environment for the database access path and destination, an archive of uploaded images beside each dump, optional retention in days, and an optional copy to another machine. With no new settings it behaves exactly as today.
- `docs/OPERATIONS.md`: install, provision, deploy, backup and a restore runbook.

**Clean database (B7)**
- `scripts/provision.sh` creates a named empty database and runs `--provision` against it: one owner account, branch 1, the default shop profile and printer settings, no menu, no tables, no orders. A proof run checks those counts and drops the scratch database.
- `scripts/cleanup_fixtures.sh` also deactivates suite fixture staff accounts and branches (names and emails carrying a run stamp). The owner account, the showcase staff and branch 1 are never touched.

**Docs**
- README setup and `.env.example` brought up to date with every environment variable the app reads.
- A CI workflow that runs `scripts/check.sh` (committed with the rest, not pushed).

## Out of scope

- The deployment-target decision (shop LAN or VPS): the bundle and units work for both. Printer reachability on a VPS stays with the owner decision (audit §7.1).
- Pushing, tagging a release candidate and splitting the checkpoint commit (owner decision, audit §7.9).
- Running the suites in CI against a throwaway database (needs the suites to take a base URL and database name; recorded as a follow-up).
- Brand, Square and the comfort pass (later phases).

## Gates

- **Money rules:** none touched.
- **Database:** no migration. The dev database changes only through `cleanup_fixtures` (deactivating fixture accounts and branches), which already takes a proven backup first.
- **UI:** none.
- **Removed functionality:** none. Production stops migrating at boot (moved to the deploy path, not removed).

## Capabilities

- `operations` (new): build, run, provision, deploy, backup and restore.
