# Validation checkpoint — 2026-12-17

## Confirmed CI result

GitHub Actions run [49999458958](https://github.com/chase920/audit-project-manager/actions/runs/49999458958) completed successfully.

| Job | Result | Verified scope |
|---|---|---|
| Frontend and Rust verification | Success | npm dependencies, TypeScript/Vite production build, Rust Clippy, cargo check, complete Rust tests |
| Unix path and symlink regression tests | Success | Linux Tauri prerequisites, Unix-specific path and symlink regression tests |
| Build Windows installers | Success | Windows NSIS and MSI packaging, artifact upload |

The Windows artifact is available as `audit-project-manager-windows-0d20af0dbac40826c87912f1eaac430873d42504` (artifact ID `17092120576`, 7,860,534 bytes). The run also produced the dependency-lockfile artifact used by the packaging workflow.

This is a successful CI build and automated test result. It is not evidence of installation or runtime acceptance on a physical Windows 10 device.

## Current acceptance status

### Passed in CI
- TypeScript type-check and Vite production build.
- Rust Clippy hygiene checks.
- Rust `cargo check`.
- Complete Rust automated test suite.
- Unix path and symlink regression suite.
- Windows NSIS and MSI installer generation and artifact upload.

### Still required before stable release
- Download and inspect the exact NSIS/MSI artifacts and SHA-256 manifest.
- Clean installation on Windows 10.
- Upgrade installation over a prior build.
- First launch, close/relaunch, and process-exit behavior.
- Create/open/switch projects and verify persistence after restart.
- Import, update, and restore evidence versions; verify hashes.
- Exercise task history, evidence relations, backup and restore.
- Verify SQL version history, external run records, result attachments, and complete ZIP export. The application must not connect to a database or execute SQL.
- Verify PDF preview and invalid/oversized/path-traversal file handling.
- Run a realistic multi-module audit workflow and record defects.

## Parallel workstreams

- Main feature line: close the remaining Windows 10 runtime acceptance gaps and freeze feature scope only after core modules are complete.
- Regression line: extend migration, backup/restore, and project-open security fixtures.
- SQL archive line: harden archive path and database access boundaries; preserve version/run/artifact history.
- CI line: strengthen artifact verification and ensure failed validation never publishes or replaces a valid manifest.

## Release decision

Do not mark the application stable solely because Actions is green. Keep the release blocked until Windows 10 installation, upgrade, launch, project lifecycle, backup/restore, SQL archive, and PDF preview checks are recorded as passed.
