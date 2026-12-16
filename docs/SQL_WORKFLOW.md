# SQL Script and Run-Result Workflow

## Purpose and boundary
This module is an audit workpaper and evidence organizer. Users execute SQL themselves in their existing browser-based business system. The desktop app never connects to a database, executes or submits SQL, stores database credentials, or automates the browser.

## User workflow
1. Create or import a SQL script; assign title, business/topic, dialect, purpose, tags, and notes.
2. Save changes as a new immutable script version. Keep prior versions and text diffs.
3. Copy/use the selected version in the external business system and execute it there.
4. Return to the app and create a run record against that exact script version.
5. Enter run context and outcome, add a concise result summary, and optionally import one or more result files exported by the external system.
6. Link the run and its attachments to a daily log, anomaly, evidence item, or deliverable.
7. Filter and summarize run history; select a scope and export a portable evidence package.

## Data model
| Record | Key fields | Rules |
|---|---|---|
| SqlScript | id, title, topic, dialect, purpose, tags, current_version_id | Stable identity; not the historical content itself |
| SqlScriptVersion | id, script_id, version_no, content_hash, content, created_at, change_note | Immutable; edits create another version |
| SqlRunRecord | id, script_id, script_version_id, run_at, platform_label, audit_subject, context, outcome, row_count, duration, summary | Append-only run event; values are user-entered |
| SqlRunArtifact | id, run_id, relative_path, media_type, size, sha256, imported_at | Original imported result file; preserve bytes |
| SqlRunAmendment | id, run_id, created_at, author_note, amendment | Append-only correction/supplement; do not overwrite original run |

Fields such as operator, returned row count, duration, or execution status are optional because the external platform may not expose them. The application must not fabricate or infer them.

## Result attachment handling
- Initial formats: CSV, TSV, XLS/XLSX, PDF, and other file types supported by the general asset importer.
- Detect type from file signature and extension hints; preserve the original file byte-for-byte.
- Store files under the project, with metadata and SHA-256 in SQLite.
- Permit multiple files per run and allow the user to add explanatory notes.
- Treat result files as sensitive audit evidence; local-only by default.
- Never silently replace an attachment. A replacement is a new artifact/import event with a clear relationship.

## Search and aggregation
Support filtering by project, script, script version, date range, topic/business, platform label, outcome, and linked anomaly/deliverable. Summaries may include run counts, user-entered row counts, and result-attachment counts. Clearly distinguish recorded values from computed totals.

## One-click export
The export wizard should allow a user to select scripts, versions, runs, and date/topic scope. Produce a local ZIP package containing:
- sql/scripts/<script-id>/v<version>.sql
- runs.csv (UTF-8 with headers)
- manifest.json (stable IDs, version links, metadata, relative paths, SHA-256)
- results/<run-id>/<original-filename> (original bytes)
- Optional README.md with a human-readable index and summary

Export rules:
- Include only explicitly selected records and their required parent references.
- Keep original result files unchanged.
- Sanitize archive entry names and reject path traversal.
- Detect duplicate filenames and resolve them without losing the original name in the manifest.
- Report missing files, unreadable files, and skipped items before completing.
- Never upload the package or include unrelated project content.

## Acceptance tests
- Editing a script creates a new version and leaves previous content unchanged.
- A run record always references an existing script version.
- Changing the current script version does not change historical run references.
- Multiple result artifacts can attach to one run and retain byte-identical hashes.
- Amendments preserve original run metadata.
- Export contains exactly the selected scripts/runs/artifacts and all manifest hashes verify.
- Malformed paths, duplicate filenames, missing attachments, and oversized exports fail safely with clear messages.
- No database driver, connection string, credential field, SQL execution command, or browser automation dependency is present.
