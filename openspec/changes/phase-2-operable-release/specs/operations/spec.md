# Spec Delta

## Purpose

How a TIMuRu installation is built, started, provisioned, deployed, backed up and restored, so that one person can run a shop's installation safely without the source tree.

## ADDED Requirements

### Requirement: Release bundle
The project SHALL produce a release bundle containing the optimised server binary, the static assets, a production config template and the service unit files. The bundle SHALL run on a host without the source tree.

#### Scenario: Bundle runs away from the source tree
- **WHEN** the bundle is unpacked into a directory outside the repository and started with `CONFIG_PATH`, `ASSETS_DIR`, an absolute `log_dir` and an absolute `uploads_dir`
- **THEN** pages, CSS, images and uploaded photos are served, and logs are written under the configured `log_dir`

### Requirement: Runtime sizing
The worker thread stack size and the database pool size SHALL be configuration settings with defaults of 8 MiB and 15 connections.

#### Scenario: Defaults apply
- **WHEN** the config file sets neither value
- **THEN** worker threads get 8 MiB stacks and the pool holds at most 15 connections

### Requirement: Provision mode
`server --provision` SHALL apply pending migrations, prepare the runtime database role, create the owner account from `STAFF_EMAIL`/`STAFF_PASSWORD` when the staff table is empty, report what it did, and exit with status 0 without listening on any port. It SHALL exit non-zero on any failure.

#### Scenario: Fresh database
- **WHEN** `--provision` runs against an empty database with owner credentials set
- **THEN** the database holds every migration, exactly one active staff account holding every permission, branch 1, its shop profile and its printer settings, and no menu items, tables or orders

#### Scenario: Already provisioned
- **WHEN** `--provision` runs again against the same database
- **THEN** it applies nothing, creates no account and exits 0

### Requirement: Production boot gate
In `environment = "production"` the server SHALL refuse to start, naming each problem, when `log_dir` is not absolute, `uploads_dir` is unset or not absolute, `ASSETS_DIR` is unset or not absolute, or any migration is pending. In `dev` none of these refuse, and pending migrations are applied at boot as before.

#### Scenario: Pending migration in production
- **WHEN** a production server starts against a database missing one embedded migration
- **THEN** it exits non-zero with a message naming the pending migration and telling the operator to run the deploy script (which backs up and then provisions), and it applies nothing

#### Scenario: Relative paths in production
- **WHEN** production config sets `log_dir = "logs"` and no `uploads_dir`
- **THEN** startup is refused naming both settings

### Requirement: Service supervision
The service unit SHALL restart the app whenever it exits, read secrets from an env file outside the bundle, and pass explicit asset, upload, log and config paths.

#### Scenario: Crash restart
- **WHEN** the server process is killed
- **THEN** the service manager starts it again within ten seconds

### Requirement: Proven backups with retention and photos
Every backup SHALL be restored into a scratch database and its per-table row counts compared with the live database; only a matching backup reports PROVEN. Each backup SHALL also archive the uploaded images. When retention is set, backups and archives older than that many days SHALL be deleted only after a new backup has been PROVEN. When a copy target is set, the proven dump and archive SHALL be copied there. With none of the new settings, behaviour SHALL be unchanged.

#### Scenario: Retention after proof
- **WHEN** a backup runs with retention 14 days and a dump from 20 days ago exists
- **THEN** the new dump is proven first, then the 20-day-old dump and its image archive are deleted, and dumps from the last 14 days remain

#### Scenario: Failed proof keeps old backups
- **WHEN** the scratch restore of a new dump fails
- **THEN** the script reports BACKUP NOT PROVEN, exits non-zero and deletes nothing

### Requirement: Deploy with backup first
The deploy script SHALL take a proven backup before applying migrations, then provision, install the new bundle, restart the service and check `/healthz`. It SHALL stop before migrating when the backup is not proven, and SHALL print the rollback steps when the health check fails.

#### Scenario: Unproven backup stops the deploy
- **WHEN** the backup step does not report PROVEN
- **THEN** no migration runs and the running service is untouched

### Requirement: Clean installation
The project SHALL provide a script that creates a clean installation database (as in "Fresh database" above) for production use, so a production installation never starts from the development database.

#### Scenario: Provision proof
- **WHEN** the provision script runs its proof mode
- **THEN** it creates a scratch database, provisions it, reports 1 staff, 1 branch, 0 menu items, 0 tables, 0 orders, 1 printer-settings row and 1 shop profile, and drops the scratch database

### Requirement: Fixture hygiene in development
The fixture cleanup SHALL deactivate suite fixture staff accounts and branches, identified by a run stamp in their email or name, and SHALL never change the owner account, the showcase staff or branch 1.

#### Scenario: Cleanup after a battery
- **WHEN** `scripts/cleanup_fixtures.sh` runs after a suite battery
- **THEN** no active staff account or branch carries a run stamp, and the owner account, showcase staff and branch 1 stay active
