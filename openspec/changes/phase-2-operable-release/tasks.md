# Tasks

## 1. Workbook

- [x] 1.1 Write `docs/workbooks/WORKBOOK_OPERABLE_RELEASE.md` with expected results (OR-01…) for every scenario in this change's spec. Verify: every scenario maps to an OR ID

## 2. Runtime and provision mode

- [x] 2.1 Config `worker_stack_mib` (default 8) and `db_max_connections` (default 15), clamped; runtime builder in `server/src/main.rs`; pool options read the setting. Verify: unit tests for the clamps; dev boot works
- [x] 2.2 Migration policy (apply vs refuse pending) and pending detection; `--provision` mode (migrate, role, bootstrap, summary, exit). Verify: provision proof (task 4.1) and a production-mode boot against a database with a pending migration refuses with the version named
- [x] 2.3 Production gate: absolute `log_dir`, `uploads_dir` set and absolute, `ASSETS_DIR` set, absolute and existing. Verify: configuration unit tests; a production boot with relative paths names each problem

## 3. Bundle, service, backup, deploy

- [x] 3.1 `scripts/build_release.sh` and `deploy/` files (app unit, backup unit and timer, env example, production config example). Verify: a bundle builds; started from `/tmp` with absolute paths on a spare port against the dev database (dev environment), it serves `/healthz`, a guest page and CSS, and writes logs to the given dir
- [x] 3.2 `scripts/backup_db.sh` settings (mode, names, uploads archive, retention after proof, copy target), defaults unchanged. Verify: a default run still prints PROVEN; a run with retention against a scratch destination containing an aged fake dump deletes it only after PROVEN; the uploads archive lists the photos
- [x] 3.3 `scripts/deploy.sh` with `DEPLOY_DRY_RUN=1`. Verify: a dry run prints the steps in order; a forced backup failure stops before provisioning
- [x] 3.4 `docs/OPERATIONS.md` (install, provision, deploy, backup, restore runbook); README setup and `.env.example` cover every variable the app reads. Verify: grep of `env::var` names in the code against `.env.example`

## 4. Clean database and hygiene

- [x] 4.1 `scripts/provision.sh` with `--proof`. Verify: proof prints the counts in the spec and drops the scratch database
- [x] 4.2 `cleanup_fixtures.sql` deactivates run-stamped fixture staff and branches and deletes their sessions; run `scripts/cleanup_fixtures.sh`. Verify: 0 active run-stamped accounts or branches; owner, showcase staff and branch 1 active; showcase check (43 items, 18 tables)
- [x] 4.3 CI workflow running `scripts/check.sh`. Verify: the YAML parses; the same commands pass locally

## 5. Regression and review

- [x] 5.1 `scripts/check.sh` passes; suites touching boot, config and fixtures run standalone with 0 failed (tamper, rbac, branches, staff), then `scripts/cleanup_fixtures.sh` and the showcase check
- [x] 5.2 Record outcomes in the workbook; self-review the phase diff; present for owner review. No commit without approval; never push
