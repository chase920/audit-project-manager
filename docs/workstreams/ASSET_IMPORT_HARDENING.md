# Evidence import hardening

## Scope
- Reject a project root that is itself a symlink or a special file before canonicalizing it.
- Keep existing checks for the real `.audit` directory, regular SQLite database, and symlink-free destination directories.
- If the database transaction fails after file staging/publication, remove the staged destination and first-version snapshot so an import is not left half-committed.
- Validate known file signatures against extensions; unknown and text-oriented formats remain importable. This check is not malware scanning or full format parsing.

## Regression coverage
- Reject a symlinked project root and prove no file is written through the alias.
- Replace a project's database with a valid but uninitialized SQLite file to force the asset INSERT to fail after file publication; verify both the published evidence file and snapshot are removed.
- The asset import module now includes regression tests for file signature validation, path safety, and rollback cleanup.

## Deliberate remaining work
- This does not yet provide injected failures for every filesystem operation, concurrent import collision testing, or a full attachment path validation matrix.
- The directory skeleton may remain empty after a failed import; no evidence payload or version snapshot file remains.
- Signature checks only establish basic format consistency, not whether a file is safe to open.
- Full format-specific metadata extraction remains separate work.

## Acceptance
- Windows and Unix CI must pass frontend build, Clippy, cargo check, and the full Rust suite.
- Unix CI must execute symlink-specific cases.
- Windows 10 runtime acceptance remains a separate release gate.
