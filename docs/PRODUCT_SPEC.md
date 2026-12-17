# Audit Project Manager — Product Specification

## Product vision
A local-first audit project workspace combining document management, SQL knowledge management, daily inspection logs, anomaly tracking, deliverable management, and traceable evidence relationships.

## Product principles
1. Local-first: audit source files remain on the user's device by default.
2. Files remain open: source documents and Markdown/SQL files remain accessible outside the application.
3. Relationships are first-class: notes, scripts, evidence, anomalies, and deliverables link bidirectionally.
4. Traceability: preserve recoverable versions for important assets and immutable run history.
5. Lightweight runtime: Rust + Tauri; avoid unnecessary services.
6. Windows-first delivery: prioritize Windows 10 development, testing, packaging, and usability. Consider UOS only after the Windows edition is stable.
7. Safe by default: never commit real audit materials, customer data, project databases, credentials, or production connection details.

## Initial modules
- Project workspace and templates
- Reference materials: Public / Specialized categories
- SQL script and run-result management:
  - Store scripts and organize by project/business/topic/dialect; annotate purpose, assumptions, parameters, and usage.
  - Syntax highlighting and offline/static syntax checks only.
  - Maintain immutable script versions and readable text diffs.
  - Record each external execution as a separate run record linked to the exact script version used.
  - Allow users to manually enter run metadata and result summaries, and import result files exported from their existing business systems (for example CSV, XLSX, PDF, or other supported files).
  - Preserve imported result files byte-for-byte; associate multiple result attachments with one run record.
  - Support filtering, aggregation, and one-click export of selected scripts, script versions, run records, summaries, and original result attachments.
  - The application must not connect to databases, submit queries, execute scripts, store production connection credentials, or automate browser workflows.
- Browser-based audit workflow: users perform actual SQL queries in their existing browser-based business/audit platforms. The desktop app records the scripts and results after the user returns from that workflow; it does not automate or replace those web workflows.
- Daily inspection logs with Markdown and backlinks
- Anomaly register with categories, status, evidence, and versions
- Project file map and full-text search
- Project dashboard with cross-module counts and a read-only database/file/evidence integrity report
- Unified search across assets, daily logs, anomalies, SQL scripts, deliverables, and audit tasks
- Audit task planning with owners, priorities, planned dates, status history, review conclusions, and evidence links
- Local read-only PDF preview with project-root path validation, size limits, and no remote upload
- Deliverables with tags and anomaly/evidence links
- Embedded Markdown editor and document preview

## SQL run record requirements
Each run record should capture, where available:
- Script ID and immutable script-version ID/hash
- Run date/time, business system/platform label, audit subject, and operator-entered context
- User-entered execution outcome/status, elapsed time, and returned row count (optional; never inferred)
- Result summary/observations and follow-up notes
- One or more original result attachments, with filename, detected type, size, and SHA-256
- Links to daily logs, anomalies, evidence, and deliverables

A script edit creates a new script version; it never rewrites old versions. A new run always points to the exact version selected for that run. Result attachments and run metadata are versioned/immutable records; corrections are appended as amendments or a new run, not silent overwrites.

## One-click export
Provide a guided export that can package a chosen scope (project, scripts, date range, business topic, or selected runs). The portable ZIP should contain:
- Script text and selected historical script versions
- Run records and result summaries in UTF-8 CSV plus a machine-readable JSON manifest
- Original result attachments without content rewriting
- A manifest mapping scripts, versions, runs, attachment hashes, and related audit records
- Optional Markdown index/summary for human review

Export must be deterministic where practical, report skipped/unsupported items, avoid leaking unrelated project data, and never upload content. Users choose the destination locally.

## MVP acceptance criteria
- Windows 10 app launches reliably and supports light/dark/graphite themes.
- Users can create, open, and switch local projects.
- Project metadata is stored in SQLite; source files remain in ordinary folders.
- Import recognizes file signatures independently of extensions.
- Public/Specialized material classification works.
- Markdown notes and SQL files link to project assets.
- SQL library supports storage, comments/annotations, immutable script versions, and optional static syntax validation only.
- Users can manually record an external SQL run, link it to an exact script version, and attach original result files.
- Users can browse/filter run history and export selected scripts, runs, summaries, and attachments as a local ZIP package.
- Tests cover migrations, path safety, version/run traceability, export manifests, and relationship integrity.
- CI produces a Windows installer; UOS compatibility is a later, separately validated phase.
