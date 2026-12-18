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


## Atomic no-overwrite file publication

- Exported files must not be published with a check-then-rename sequence: another process can create the destination between the existence check and rename, and rename may replace it on some platforms.
- Stage the complete output in a uniquely created temporary file in the destination directory, flush it, then publish with an atomic no-clobber primitive such as a same-filesystem hard link.
- If the filesystem does not support the required no-clobber primitive, fail closed and explain the limitation. Do not fall back to a potentially overwriting rename.
- Add a regression test that attempts publication when the destination already exists and verifies the original bytes remain unchanged.
- After successful publication, temporary-file cleanup failure must not be reported as if publication failed; otherwise the caller may retry and create confusing duplicate output.
