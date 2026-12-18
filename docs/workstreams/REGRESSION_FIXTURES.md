# Cross-module regression fixtures workstream

## Goal
Reduce repeated setup cost and catch data-loss or compatibility defects across project lifecycle, SQLite migrations, evidence relationships, backup/restore, and preview boundaries.

## Scope
- Build reusable temporary-project fixtures for fresh projects and legacy schema versions.
- Cover migration paths v3 -> v5 and idempotent reopen behavior.
- Exercise evidence links across assets, daily logs, anomalies, SQL runs, deliverables, and audit tasks.
- Verify backup/restore preserves database rows, event history, immutable snapshots, and attachments.
- Add malformed-path, missing-file, symlink, hash-mismatch, and rollback cases where the existing APIs permit deterministic tests.
- Keep tests isolated with temporary directories and databases; avoid shared mutable fixtures.

## Acceptance
- Each fixture creates an isolated project and cleans up after itself.
- Legacy migration tests assert both resulting schema version and preserved business data.
- Relationship tests cover valid link, duplicate link, unlink, missing entity, and integrity scan.
- Backup/restore tests detect tampered, missing, and unexpected files and never overwrite an existing destination.
- Test names identify the invariant being protected, not just the implementation function.

## Implementation rule
Add a focused regression test before changing production behavior. Run the complete Rust test suite in the Windows CI gate before merging.

- CI runs the regression suite on Windows and Ubuntu; Unix-only symlink tests are exercised on Ubuntu rather than silently skipped on Windows.
