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
3. Domain services: project, asset, version, search, link, and audit-log rules.
4. Persistence: SQLite repositories and migrations.
5. Filesystem: project folders, safe import, hashing, version snapshots.

## SQL library boundary
SQL scripts are stored reference materials, not executable jobs. The app may provide syntax highlighting, comments/annotations, metadata, version history, and offline/static syntax validation. It must not include database drivers, connection profiles, credential storage, query submission, query execution, or browser automation. Actual SQL work remains in the user's existing browser-based business/audit system. Do not add a feature that copies query results from those sites unless explicitly scoped and security-reviewed later.

## Storage model
A project is a normal directory:
- `.audit/project.db`: metadata and relationships
- `.audit/index/`: rebuildable search index/cache
- `.audit/versions/`: content-addressed historical snapshots
- `01_调阅资料/公共/`
- `01_调阅资料/专门/`
- `02_SQL脚本/`
- `03_检查日志/`
- `04_异常数据/`
- `05_项目成果/`
- `06_附件/`

Use stable IDs and project-relative paths. Validate every path to prevent traversal and symlink escape.

## Core entities (first pass)
Project, Asset, AssetVersion, Tag, typed Link, DailyLog, Anomaly, Deliverable, SearchDocument, SqlScriptMetadata.

## Versioning
- SHA-256 content hash for integrity and deduplication.
- Preserve original files byte-for-byte.
- Store snapshots for versioned assets.
- Text diff for Markdown/SQL; binary versions are full snapshots initially.
- Separate content version from workflow status.

## Security and reliability
- No telemetry by default.
- No project content in CI logs or test artifacts.
- Archive extraction rejects path traversal, enforces size/count limits, and avoids symlink escapes.
- Detect file types using signatures plus extension hints; never trust extension alone.
- Version and test SQLite migrations.
- Backups use a consistent database snapshot plus asset/version files.
- No database execution or production database connectivity in the product scope.

## Platform strategy
Windows 10 is the primary and exclusive delivery priority for the initial milestones: allocate development, CI, usability, regression, and packaging effort to Windows first. Keep core Rust modules portable where this does not slow Windows delivery. Defer UOS build and compatibility work until the Windows edition reaches a stable milestone; do not claim Linux compatibility before building and testing on the target distribution.
