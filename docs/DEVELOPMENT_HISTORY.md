# Development history

This log records verifiable engineering milestones. It distinguishes merged code, automated validation, packaged artifacts, and target-device acceptance; these are not interchangeable.

## 2026-12-18 — Windows foundation, migration coordination, and reproducible installers

### Scope and changes
- Integrated the Windows-first Tauri 2 foundation with the current project lifecycle, local SQLite store, evidence/version workflows, logs, SQL script/version/run-record/archive workflows, anomalies, deliverables, audit tasks, typed evidence links, dashboard, search, integrity reports, file map, Markdown links, and bounded PDF/DOCX/XLSX preview.
- Merged PR #42: Windows reproducible build and installer artifact verification, including NSIS x64 and MSI x64 packages, a machine-readable artifact manifest, and SHA-256 checks.
- Merged PR #43: centralized SQLite migration coordination and historical schema upgrade fixtures. Added a preflight guard that rejects a database schema newer than the application supports before migration writes begin.
- Updated the Windows build workflow so pushes to `feat/sqlite-project-foundation` also run the installer job; previously that job was limited to release refs.
- Recorded the exact tested source revision: `fcd16f33491a61b73dfc09eb7e8c5bfdbdf25d4c`.

### Verification evidence
- GitHub Actions run [50326418018](https://github.com/chase920/audit-project-manager/actions/runs/50326418018) completed successfully.
- Successful jobs: Frontend and Rust verification; Unix path and symlink regression tests; Build Windows installers.
- The Windows installer artifact contains:
  - `审计项目管理器_0.1.0_x64-setup.exe`
  - `审计项目管理器_0.1.0_x64_zh-CN.msi`
  - `windows-artifact-manifest.json`
- The manifest hashes were independently checked against the downloaded installer files.
- EXE SHA-256: `2cbcdb3125d4514ebe51cd6ee3b9c0acd5c61db67f5a181893fa5020b5b4c0e4`
- MSI SHA-256: `4cd230cffeef5772688744204403fd7735f24931757ccb21a0bd12e6f2b8e2d4`

### Remaining acceptance work
- No physical Windows 10 clean-install, upgrade, first-launch, or complete business-workflow acceptance is claimed by this CI run.
- The feature foundation still requires deliberate reconciliation with `develop`; do not merge the long-lived integration PR blindly.
- The 0.1.0 installers are verified CI build artifacts / release candidates, not proof of a fully accepted stable release.
- Do not create a stable release tag until the completion plan's P0–P3 gates and Windows 10 acceptance are satisfied.

## Earlier engineering milestones (summary)

- Hardened project roots and imports against symlinked/special roots, path traversal, partial publication, and database transaction failure cleanup.
- Consolidated Office preview onto a bounded Rust ZIP/OOXML parsing path instead of duplicating unsafe/unbounded frontend parsing.
- Added SQL archive export with immutable script versions, externally recorded runs, amendments, result attachments, manifest hashes, and atomic destination publication.
- Added Markdown wiki links/backlinks, date-filtered cross-module search, typed evidence relationships, audit task history, integrity reporting, and project file map integration.
- Maintained the SQL safety boundary: scripts and externally supplied results are stored and organized; the application does not connect to databases, execute SQL, store credentials, or automate database clients.

For the current implementation scope and open work, see [ROADMAP.md](ROADMAP.md) and [WINDOWS_COMPLETION_PLAN.md](WINDOWS_COMPLETION_PLAN.md). For mandatory coding and security rules, see [ENGINEERING_QUALITY.md](ENGINEERING_QUALITY.md).
