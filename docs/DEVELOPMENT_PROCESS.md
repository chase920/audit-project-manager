# Development and Verification Process

## Priority
Windows 10 is the sole delivery priority while the core product is being developed. UOS work starts only after the Windows edition is stable.

## Efficient development cadence
1. Work in small, coherent feature slices on develop; keep each change reviewable and committed.
2. Build shared foundations before dependent modules: real project workspace, SQLite migrations, file and version services, then business modules.
3. Add focused unit tests and domain-level checks alongside the relevant code where practical. These are not installer packaging runs.
4. Avoid producing Windows installers for every small feature change. Ordinary pushes to develop do not trigger the release packaging workflow.
5. Keep a visible list of known blockers and incomplete acceptance criteria; never describe a module as complete based only on a UI mock or placeholder.

## Full integration and release gate
After all planned core modules are implemented:
- Freeze feature scope and run the integrated Windows test plan.
- Test SQLite migrations, project open/switch, data integrity, version history, links, import/export, and backup/restore.
- Test malformed and unusually large files, archive path traversal, duplicate names, missing attachments, and interrupted operations.
- Verify SQL script-version to run-record traceability and exported manifest hashes.
- Resolve all compile, packaging, and runtime blockers.
- Build installers from the exact release candidate commit.
- Verify installer artifacts, clean installation, upgrade, first launch, normal operation, and uninstall.
- Publish only after the complete acceptance suite passes. Failed checks block release.

## Current known build blocker
The last observed Windows Actions run completed the frontend build but failed during Rust/Tauri build because src-tauri/icons/icon.ico was missing. Installer steps were skipped. Resolve this as part of the Windows release-readiness gate; do not claim a Windows installer exists until a later run succeeds and its artifacts are verified.

## SQL boundary
The application stores SQL scripts, immutable script versions, user-entered external run records, result summaries, and imported result files. It does not connect to databases, execute SQL, store production credentials, or automate browser workflows.

## Database path safety standard (2026-12-18)

Every business module that opens the project SQLite database must validate the filesystem objects before opening the database:
- Resolve the selected project root to its canonical path.
- Inspect `.audit` with `symlink_metadata`; reject symlinks and non-directory objects.
- Inspect `.audit/project.db` with `symlink_metadata`; reject symlinks and non-regular files.
- Use explicit SQLite open flags. Read-only operations use `SQLITE_OPEN_READ_ONLY`; modules that perform schema migrations or writes must use `SQLITE_OPEN_READ_WRITE`.
- Add Unix symlink regression tests where the platform supports symlink creation. Keep Windows-safe tests for ordinary path behavior; do not assume Unix case sensitivity or invalid filename characters.
- Do not treat a successful compile as proof of path safety. Run the full Rust test suite and inspect both Unix and Windows CI results.

This standard is being applied incrementally across SQL scripts, daily logs, audit tasks, deliverables, evidence links, project insights, and project reports. Any module not yet migrated remains a tracked security-hardening item until reviewed and tested.
