# Architecture (initial)

## Stack
- Desktop shell: Tauri 2
- Backend/domain: Rust
- Frontend: React + TypeScript
- UI: Tailwind CSS + selectively adopted shadcn/ui
- Database: SQLite; evaluate SQLx versus rusqlite with a small benchmark
- Search: SQLite FTS5
- Markdown editor: CodeMirror 6
- SQL editing: CodeMirror 6 SQL language support; scripts stored as text with metadata and comments
- PDF preview: PDF.js
- Relationship map: Cytoscape.js
- Excel extraction: calamine
- ZIP handling: maintained Rust zip crate
- 7z: maintained 7-Zip integration after license/security review
- DOCX preview: docx-preview or controlled conversion fallback
- OFD: dedicated parser/renderer evaluation required

## Layering
1. UI: navigation, themes, editor and preview.
2. Tauri commands: narrow, validated application boundary.
3. Domain services: project, asset, version, search, link, run-record, and export rules.
4. Persistence: SQLite repositories and migrations.
5. Filesystem: project folders, safe import, hashing, version snapshots, and export staging.

## SQL library and run-result boundary
SQL scripts are reference materials, not executable jobs. The app may provide syntax highlighting, comments/annotations, metadata, immutable version history, text diffs, and offline/static syntax validation. It must not include database drivers, connection profiles, credential storage, query submission, query execution, or browser automation.

Actual SQL execution remains in the user's existing browser-based business/audit system. After external execution, the user records run details manually and/or imports result files exported by that system. Do not automate result scraping or browser control.

Recommended domain records:
- SqlScript: stable script identity, title, category, dialect, purpose, tags, current version pointer.
- SqlScriptVersion: immutable content snapshot, version number, SHA-256, created timestamp, change note.
- SqlRunRecord: immutable run event linked to SqlScript and exact SqlScriptVersion; includes manually entered time/context/outcome/row count/duration/summary.
- SqlRunArtifact: original imported result file linked to a run; stores project-relative path, detected media type, size, SHA-256, and import timestamp.
- SqlRunAmendment: append-only correction/supplement to a run record, preserving the original entry.

Never infer execution success, row count, or timing from imported data unless a future explicitly specified parser can reliably identify it; default to user-entered values. A script edit creates a new version. A run must keep pointing to the version actually used. Corrections must not silently overwrite run history.

## SQL export package
A user-triggered local export packages selected scripts, versions, run records, summaries, and original result artifacts. Use a ZIP container with:
- SQL source files organized by script/version
- UTF-8 CSV run index for spreadsheet review
- JSON manifest with stable IDs, version links, relative paths, and SHA-256 hashes
- Original result attachments byte-for-byte
- Optional Markdown overview

Export must use an explicit selection scope, validate paths, prevent archive path traversal, avoid unrelated project files, and report failures/skipped artifacts. No upload or remote export service.

## Storage model
A project is a normal directory:
- .audit/project.db: metadata and relationships
- .audit/index/: rebuildable search index/cache
- .audit/versions/: content-addressed historical snapshots
- 01_调阅资料/公共/
- 01_调阅资料/专门/
- 02_SQL脚本/
- 03_检查日志/
- 04_异常数据/
- 05_项目成果/
- 06_附件/

Use stable IDs and project-relative paths. Validate every path to prevent traversal and symlink escape. Imported result artifacts should be stored in a dedicated project subfolder and referenced by metadata, not embedded as large blobs in SQLite.

## Core entities (first pass)
Project, Asset, AssetVersion, Tag, typed Link, DailyLog, Anomaly, Deliverable, SearchDocument, SqlScript, SqlScriptVersion, SqlRunRecord, SqlRunArtifact, SqlRunAmendment.

## Versioning
- SHA-256 content hash for integrity and deduplication.
- Preserve original files byte-for-byte.
- Store snapshots for versioned assets.
- Text diff for Markdown/SQL; binary versions are full snapshots initially.
- SQL script versions and SQL run records have separate lifecycles.
- A run references a fixed script version; never update its historical reference.
- Corrections to run metadata are append-only amendments.
- Workflow status is separate from content version.

## Security and reliability
- No telemetry by default.
- No project content in CI logs or test artifacts.
- Archive extraction rejects path traversal, enforces size/count limits, and avoids symlink escapes.
- Detect file types using signatures plus extension hints; never trust extension alone.
- Version and test SQLite migrations.
- Backups use a consistent database snapshot plus asset/version files.
- No database execution or production database connectivity in the product scope.
- Treat imported query results as potentially sensitive audit evidence; keep local by default and require explicit user action for export.

## Platform strategy
Windows 10 is the primary and exclusive delivery priority for the initial milestones: allocate development, CI, usability, regression, and packaging effort to Windows first. Keep core Rust modules portable where this does not slow Windows delivery. Defer UOS build and compatibility work until the Windows edition reaches a stable milestone; do not claim Linux compatibility before building and testing on the target distribution.
