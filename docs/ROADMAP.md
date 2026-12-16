# Development Roadmap

## Milestone 0 — Repository and engineering foundation
- [x] Create repository and develop branch
- [x] Define product principles and architecture
- [x] Add Tauri 2 + React + TypeScript workspace scaffold
- [x] Add Windows GitHub Actions workflow (PR validation, manual run, and release tags)
- [ ] Add contribution guidance

## Milestone 1 — Windows desktop shell and project lifecycle
- [x] Responsive workspace shell and light / dark / graphite themes
- [x] Create a project in a user-selected empty directory
- [x] Initialize the project folder layout and local SQLite database
- [x] Open an existing project by validating and reading its local database
- [x] Add UI actions for creating and opening projects
- [ ] Verify create / open flows on Windows after CI passes
- [ ] Persist and restore the project registry independently of browser local storage

## Milestone 2 — Project storage foundation
- [x] Initial SQLite schema for assets, versions, tags, links, logs, anomalies, deliverables, SQL scripts, script versions, run records, and result attachments
- [x] Initial schema version marker and foreign-key relationships
- [x] Project folder initialization
- [ ] Add forward-only schema migration runner and upgrade tests
- [x] Public / specialized evidence import with safe filename handling
- [x] SHA-256 streaming hash and immutable first-version snapshot
- [x] Read-only evidence listing from the project database
- [ ] File signature detection and format-specific metadata
- [x] Safe destination path construction and filename sanitization for imported assets
- [ ] Attachment path validation and import rollback stress tests
- [ ] SHA-256 content-addressed version snapshot service
- [x] Cross-module search service for assets, daily logs, anomalies, SQL scripts, and deliverables (LIKE-free literal matching; capped result set)

## Milestone 3 — Knowledge and SQL workflow
- [ ] Markdown editor, wikilinks, and backlinks
- [ ] Daily logs
- [ ] SQL script library: storage, organization, comments, dialect metadata, syntax highlighting, and optional static syntax validation only
- [ ] Immutable SQL script versions and text diff
- [ ] Manual SQL run records linked to exact script versions
- [ ] Import and preserve original SQL result attachments
- [ ] SQL run history search, filters, and project / topic / date summaries
- [ ] One-click local ZIP export: scripts, versions, run CSV, JSON manifest, and original result files
- [ ] Keep SQL strictly as managed text and externally supplied run records: no database connectivity, SQL execution, credential storage, or browser automation

## Milestone 4 — Audit evidence workflow
- [ ] Anomaly register and categories
- [ ] Deliverables and tags
- [x] Initial evidence relationships for assets, daily logs, and anomalies
- [ ] Extend typed relationships to SQL run records and deliverables
- [ ] Link SQL run records and result artifacts to daily logs, anomalies, and deliverables
- [ ] File map visualization

## Milestone 5 — Project visibility and integrity
- [x] Project dashboard with counts for assets, logs, anomalies, SQL scripts/runs, and deliverables
- [x] Unified cross-module search with bounded results and input validation
- [x] Read-only integrity scan for SQLite, missing files, and orphan evidence links
- [x] Recent activity timeline across six project entity types, including external SQL run records
- [x] Typed filters for six-category unified search
- [x] Markdown project summary export with integrity findings and recent activity
- [x] CSV evidence register export for assets, SQL run attachments, and deliverable versions
- [x] CSV formula-injection mitigation and protected export destinations
- [x] Unified evidence relationship manager across assets, logs, anomalies, SQL scripts/runs, and deliverables
- [x] Stable IDs and indexed lookup for evidence links, including migration of legacy null IDs
- [x] Integrity checks for dangling relationships across all six entity types
- [ ] Search result deep links and advanced filters
- [ ] Exportable integrity report and project progress summary

## Milestone 6 — Windows feature completion and release readiness
- [ ] PDF / DOCX / XLSX preview
- [ ] OFD and 7z compatibility evaluation on Windows
- [ ] Backup / restore including SQL run history and attachments
- [ ] Complete all planned core modules and freeze feature scope
- [ ] Integrated Windows regression suite, malformed-file tests, and large-project tests
- [ ] Resolve all CI / build blockers, including the Windows icon asset
- [ ] Build Windows installer(s), verify artifacts, and test clean install / upgrade / launch
- [ ] Windows release candidate and stable release

## Later platform phase — UOS
- [ ] Evaluate UOS toolchain and dependencies after Windows stability
- [ ] UOS build and compatibility validation

## Build and test cadence
- During feature development, prioritize implementation and focused module-level checks; do not package installers for every incremental change.
- Run full Windows packaging, integrated regression, installation, upgrade, and launch validation after all planned core modules are implemented and feature scope is frozen.
- The Windows workflow runs for pull requests targeting develop, can be started manually, and also runs for release tags. Installer artifacts are produced by the workflow only after the compile and test stages pass.

## Current validation note
- Project creation, project opening, and the initial SQLite schema have been committed to the development branch.
- The latest Windows Actions run is in progress; project creation/opening and evidence import are committed but not Windows-verified until Rust checks, tests, and installer build succeed.
