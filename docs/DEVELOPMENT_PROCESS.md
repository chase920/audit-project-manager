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

## Current known build blockers
- The Windows icon resource `src-tauri/icons/icon.ico` has been added and the CI resource preflight passed in run `50032473856`.
- That run then failed during Rust compilation because `main.rs` referenced `audit_project_manager_lib` while Cargo.toml had not declared the matching library crate name. APM-008 records the root cause and fix.
- Do not claim the Windows Rust checks or installer build passed until a newer run completes Clippy, cargo check, cargo test, and (when explicitly packaging) artifact verification.

## SQL boundary
The application stores SQL scripts, immutable script versions, user-entered external run records, result summaries, and imported result files. It does not connect to databases, execute SQL, store production credentials, or automate browser workflows.
