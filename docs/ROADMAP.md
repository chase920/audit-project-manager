# Development Roadmap

## Milestone 0 — Repository and engineering foundation
- [x] Create private repository
- [x] Establish develop branch
- [x] Define product principles and architecture
- [x] Add workspace scaffold and release workflow
- [ ] Add contribution guidance

## Milestone 1 — Windows desktop shell
- [x] Tauri 2 + React + TypeScript scaffold
- [x] Apple-inspired responsive workspace shell (initial shell)
- [x] Light / dark / graphite themes
- [ ] Project create, open, switch (real filesystem-backed implementation)

## Milestone 2 — Project storage foundation
- [ ] SQLite schema and migrations
- [ ] Project folder initialization
- [ ] Asset import and signature detection
- [ ] Public / Specialized material categories
- [ ] Safe file path handling
- [ ] Content-addressed version snapshot service

## Milestone 3 — Knowledge and SQL workflow
- [ ] Markdown editor
- [ ] Wikilinks and backlinks
- [ ] Daily logs
- [ ] SQL script library: storage, organization, comments, dialect metadata, syntax highlighting and optional static validation only
- [ ] Immutable SQL script versions and text diff
- [ ] Manual SQL run records linked to exact script versions
- [ ] Import and preserve original SQL result attachments
- [ ] SQL run history search, filters, and project/topic/date summaries
- [ ] One-click local ZIP export: scripts, versions, run CSV, JSON manifest, and original result files
- [ ] Confirm no database connectivity, SQL execution, credential storage, or browser automation is introduced

## Milestone 4 — Audit evidence workflow
- [ ] Anomaly register and categories
- [ ] Deliverables and tags
- [ ] Typed evidence relationships
- [ ] Link SQL run records and result artifacts to daily logs, anomalies, and deliverables
- [ ] File map visualization
- [ ] Search and indexing

## Milestone 5 — Windows feature completion and release readiness
- [ ] PDF / DOCX / XLSX preview
- [ ] OFD and 7z compatibility evaluation on Windows
- [ ] Backup / restore including SQL run history and attachments
- [ ] Complete all planned core modules and freeze feature scope
- [ ] Integrated Windows regression suite, malformed-file tests, and large-project tests
- [x] Add and validate the required Windows icon resource in CI (runtime build verification pending)
- [x] Resolve Rust library crate-name mismatch; Windows quality gates pass on commit `57322bf`
- [ ] Complete Windows installer build and verify icon integration
- [ ] Build Windows installer(s), verify artifacts, and test clean install/upgrade/launch
- [ ] Windows release candidate and stable release

## Later platform phase — UOS
- [ ] Evaluate UOS toolchain and dependencies after Windows stability
- [ ] UOS build and compatibility validation

## Build and test cadence
- During feature development, prioritize implementation and focused module-level checks; do not package installers for every incremental change.
- Run the full Windows packaging, integrated regression, installation, upgrade, and launch validation after all planned core modules are implemented and the feature scope is frozen.
- The Windows release workflow is manual (workflow_dispatch) or release-tag driven; ordinary pushes to develop do not create installer artifacts.
