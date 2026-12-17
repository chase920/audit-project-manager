# SQL history and export hardening workstream

## Goal
Make SQL script versions, externally supplied execution records, result attachments, amendments, and ZIP exports auditable and internally consistent.

## Non-negotiable boundary
The application stores SQL text and metadata only. It must not execute SQL, connect to a database, store database credentials, or automate database clients.

## Scope
- Trace script -> immutable version -> external run -> result attachment -> amendment relationships.
- Verify every run points to an existing script version and that amendments do not overwrite the original run record.
- Test attachment path containment, regular-file checks, size handling, and SHA-256 integrity where applicable.
- Verify ZIP export includes the intended script history and result artifacts, uses stable relative paths, and rejects output paths inside protected project storage.
- Add deterministic tests for empty scripts, missing version IDs, duplicate attachments, tampered attachments, formula-like filenames/metadata, and export failure cleanup.
- Check that exported metadata is sufficient to trace each result to the exact SQL version without implying that the app executed it.

## Acceptance
- External-run records remain linked to exact immutable script versions.
- Original run details and amendments remain separately traceable.
- Export is complete, deterministic in structure, and does not overwrite project data.
- All negative-path tests prove no partial/corrupt export is left behind.
- No database execution or connection capability is introduced.

- Cross-platform CI includes a Linux regression lane so archive/path handling is checked alongside Windows validation.
