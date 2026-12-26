# Workbook: staging release rehearsal (2026-12-26)

The first release, rehearsed from a clean clone at `86bbb6b`. A fresh bundle ran against a newly provisioned database, in production mode, through a Cloudflare tunnel. The full record (results, staging-vs-production differences, open items) is in `docs/DEPLOY_VPS.md` §9–§10. This workbook holds the defects the rehearsal found, with their expected results and outcomes.

| ID | Defect found | Expected after the fix | Outcome |
|---|---|---|---|
| SR-01 | On a new install, Categories → "Add a category" did nothing (it cloned the last editable row, and the only row is the read-only system category). Rows added from the sheet started hidden | "Add a category" appends a blank, editable row with Visible ticked and focus in Name, whatever rows exist. Save all creates it visible | ✅ Browser, on a fresh branch holding only the system row: 6/6 at 390/768/1440 in EN and JA. Reskin RS-13b. menu 40/40, reskin 46/46, cms 34/34 |
| SR-02 | `scripts/provision.sh` failed on the production config template: the owner role was read with its trailing `# EDIT` comment | The comment is ignored. `PROVISION_CONFIG`/`PROVISION_ENV_FILE` select another installation's settings; the defaults are unchanged | ✅ Staging provisioned from the production-shaped config. `provision.sh --proof` passes on the dev path |
| SR-03 | `scripts/deploy.sh` given the live `current` symlink as the bundle would point `current` at itself (outage) | The bundle path resolves to its real directory; `current` is switched to `timuru-<sha>` | ✅ Dry run with `<root>/current` as the argument printed `current -> timuru-86bbb6b` |

Checks that found nothing wrong (no change): a second opening float replaces the first (the Z-close expected cash counted it once). A printer confirmation the app could not read left the job pending, and it was re-offered and then settled.
