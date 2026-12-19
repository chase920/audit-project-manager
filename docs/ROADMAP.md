# Development Roadmap

> 勾选表示已有可核验实现；平台验收另行记录，UI 原型不计作完整业务模块。

## Milestone 0 — Engineering foundation
- [x] Repository, product scope, architecture and development documentation
- [x] React/TypeScript/Vite and Tauri 2 scaffold
- [x] Windows CI frontend and Rust quality gates
- [ ] Contribution guidance

## Milestone 1 — Windows desktop shell
- [x] Responsive workspace shell and themes
- [x] Project cockpit, profile and Word fact confirmation export
- [x] Project create/open via Tauri IPC and SQLite project metadata (initial slice)
- [ ] Project list reconciliation and all project metadata persisted in SQLite
- [ ] Windows 10 clean install, upgrade, launch and uninstall acceptance

## Milestone 2 — Project storage foundation
- [x] Initial SQLite project table and schema version marker
- [x] Standard project folder initialization
- [x] Reject symlink/non-directory managed paths and database files
- [ ] Versioned migration framework and failure recovery
- [ ] Asset import and file signature detection
- [ ] Public / Specialized material categories
- [ ] Complete path containment, file size and archive safety controls
- [ ] SHA-256 content-addressed snapshots and restore
- [ ] Backup / restore

## Milestone 3 — Knowledge and SQL workflow
- [ ] Markdown editor, daily logs, wikilinks and backlinks
- [ ] SQL script storage, organization, comments, dialect, highlighting and offline static validation
- [ ] Immutable SQL versions and text diff
- [ ] Manual SQL run records linked to exact script versions
- [ ] Import original result attachments byte-for-byte
- [ ] Run history search, filters and summaries
- [ ] One-click local ZIP export with CSV, JSON manifest and original attachments
- [ ] Enforce no database connectivity, SQL execution, credential storage or browser automation

## Milestone 4 — Audit evidence workflow
- [ ] Anomaly register and categories
- [ ] Deliverables and tags
- [ ] Typed evidence relationships
- [ ] Link SQL runs/results to logs, anomalies and deliverables
- [ ] File map visualization
- [ ] Search and indexing

## Milestone 5 — Windows release readiness
- [ ] PDF / DOCX / XLSX preview
- [ ] OFD and 7z compatibility evaluation
- [ ] Integrated regression, malformed-file and large-project tests
- [ ] Freeze core scope and complete release checklist
- [x] Windows icon resource and CI preflight
- [ ] NSIS/MSI artifacts, SHA-256, clean install/upgrade/launch
- [ ] Windows release candidate and stable release

## Later platform phase — UOS
- [ ] Evaluate UOS toolchain after Windows stability
- [ ] UOS build and target-device compatibility validation

## Build cadence
- PRs run frontend and Rust quality gates.
- Package candidates are built only after quality gates pass.
- Stable release requires Windows 10 device acceptance; CI alone is insufficient.
