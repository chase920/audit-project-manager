# Architecture (initial)

## Stack
- Desktop shell: Tauri 2
- Backend/domain: Rust
- Frontend: React + TypeScript
- UI: Tailwind CSS + selectively adopted shadcn/ui
- Database: SQLite; evaluate SQLx versus rusqlite with a small benchmark
- Search: SQLite FTS5
- Markdown editor: CodeMirror 6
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
Project, Asset, AssetVersion, Tag, typed Link, DailyLog, Anomaly, Deliverable, SearchDocument.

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
- Production database execution is out of MVP scope.

## Platform strategy
Windows 10 first. Keep core Rust modules portable. Validate the target UOS 20 environment early, including WebKitGTK/system-library requirements, package format, and installer behavior. Do not claim Linux compatibility until built and tested on the target distribution.
