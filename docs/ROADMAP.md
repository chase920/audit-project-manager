# Development Roadmap

## Milestone 0 — Repository and engineering foundation
- [x] Create repository and develop branch
- [x] Define product principles and architecture
- [x] Add Tauri 2 + React + TypeScript workspace scaffold
- [x] Add Windows GitHub Actions workflow (PR validation, manual run, and release tags)
- [ ] Add contribution guidance\n- [x] Define Windows feature-completion plan, parallel workstreams, and release acceptance gates ([WINDOWS_COMPLETION_PLAN.md](WINDOWS_COMPLETION_PLAN.md))

## Milestone 1 — Windows desktop shell and project lifecycle
- [x] Responsive workspace shell and light / dark / graphite themes
- [x] Create a project in a user-selected empty directory
- [x] Initialize the project folder layout and local SQLite database
- [x] Open an existing project by validating and reading its local database
- [x] Add UI actions for creating and opening projects
- [ ] Verify create / open flows on Windows after CI passes
- [x] Reject symlinked project roots, `.audit` metadata directories, and `project.db` files before opening an existing project (Unix regression tests added; Windows job verifies compilation and cross-platform tests)
- [x] Persist and restore the project registry in the native application data directory, independently of browser local storage (55 validation/persistence tests added; Windows CI and device acceptance pending)

## Milestone 2 — Project storage foundation
- [x] Initial SQLite schema for assets, versions, tags, links, logs, anomalies, deliverables, SQL scripts, script versions, run records, and result attachments
- [x] Initial schema version marker and foreign-key relationships
- [x] Project folder initialization
- [ ] Add forward-only schema migration runner and upgrade tests
- [x] Public / specialized evidence import with safe filename handling
- [x] SHA-256 streaming hash and immutable first-version snapshot
- [x] Read-only evidence listing from the project database
- [x] File signature consistency checks for known binary formats (PDF, image, ZIP/Office, 7z, OLE, RTF, GZIP); unknown/text formats remain importable; full format metadata extraction remains planned
- [x] Safe destination path construction and filename sanitization for imported assets
- [x] Reject symlinked project roots before asset import and clean published files/snapshots after database transaction failure\n- [ ] Broader attachment path validation and import rollback stress matrix (I/O fault injection and concurrent import cases remain planned)
- [x] Project backup manifest with per-file SHA-256, size inventory, and atomic directory commit
- [x] Backup restore preflight, file inventory comparison, database integrity check, and no-overwrite restore
- [ ] SHA-256 content-addressed version snapshot service
- [x] Six-category project search for assets, daily logs, anomalies, SQL scripts, SQL run records, and deliverables (literal matching; capped results)

## Milestone 3 — Knowledge and SQL workflow
- [x] Markdown wiki links and derived backlinks for daily logs/assets, with code-block exclusion and local preview routing (PR #38 merged after Windows and Unix CI)
- [x] Daily logs
- [x] SQL script library: storage, organization, comments, dialect metadata, offline structural validation, and local syntax-highlighted preview (PR #37 merged after full Windows and Unix CI)
- [x] Immutable SQL script versions with bounded read-only line comparison (PR #37 merged after full Windows and Unix CI)
- [x] Manual SQL run records linked to exact script versions
- [x] Import and preserve original SQL result attachments
- [x] SQL run history included in unified search, activity timeline, and project statistics (advanced filters/date summaries remain planned)
- [x] One-click local SQL script bundle export (SQL text bundle)
- [x] Complete SQL ZIP archive with immutable versions, external run records, amendments, result attachments, JSON manifest, and SHA-256 verification
- [x] Keep SQL strictly as managed text and externally supplied run records: no database connectivity, SQL execution, credential storage, or browser automation

## Milestone 4 — Audit evidence workflow
- [x] Anomaly register, categories, and status tracking
- [x] Deliverables archive, status tracking, immutable versions, and restore
- [x] Typed evidence relationships across assets, daily logs, anomalies, SQL scripts/runs, and deliverables
- [x] Link SQL run records and result artifacts to daily logs, anomalies, and deliverables
- [x] Audit task planning: task codes, categories, owners, priorities, planned dates, work description, conclusions, status transitions, and append-only event history
- [x] Task-to-evidence attachment links with referential integrity and removal controls
- [x] Include audit tasks in unified evidence relationships, project statistics, activity timeline, search, and Markdown summary export
- [x] Project-wide task counters independent of list filters: total/status, overdue, next-seven-day deadlines, unassigned owners, and tasks without evidence
- [x] Task status changes require a reason and append immutable event history; evidence link/unlink actions are included in the same history
- [x] One-click UTF-8 CSV export of the audit task register with spreadsheet formula-injection mitigation
- [x] Enforce append-only task event history at the SQLite layer and verify legacy v3 projects upgrade to schema v5
- [x] Project file map visualization with directory aggregation, filters, optional SHA-256, and CSV export (UOS feature integrated into Tauri 2; Windows runtime acceptance pending)

## Milestone 5 — Project visibility and integrity
- [x] Project dashboard with counts for assets, logs, anomalies, SQL scripts/runs, and deliverables
- [x] Unified cross-module search with bounded results and input validation
- [x] Read-only integrity scan for SQLite, missing files, and orphan evidence links
- [x] Recent activity timeline across six project entity types, including external SQL run records
- [x] Typed filters for seven-category unified search
- [x] Markdown project summary export with integrity findings and recent activity
- [x] CSV evidence register export for assets, SQL run attachments, and deliverable versions
- [x] CSV formula-injection mitigation and protected export destinations
- [x] Unified evidence relationship manager across assets, logs, anomalies, audit tasks, SQL scripts/runs, and deliverables
- [x] Stable IDs and indexed lookup for evidence links, including migration of legacy null IDs
- [x] Schema v4/v5 migrations for audit task planning, event history, and append-only history guards, including upgrade from existing v3 projects
- [x] Schema v5 migration enforcing append-only task event history with SQLite update/delete guards
- [x] Integrity checks for dangling relationships across all seven entity types
- [x] Search result deep links to seven entity types (UOS feature integrated into Tauri 2; Windows runtime acceptance pending)\n- [x] Unified search inclusive date range combined with entity-type filters; strict date validation and SQLite-side filtering before result cap (PR #39 merged; advanced multi-field boolean conditions remain planned)
- [x] Exportable Markdown integrity report with 14 indicators and issue list (UOS feature integrated into Tauri 2)\n- [ ] Dedicated project progress summary and advanced trend report

## Milestone 6 — Windows feature completion and release readiness
- [x] Read-only PDF preview using PDF.js: project-relative path validation, symlink/traversal rejection, 50 MB limit, binary IPC, page navigation and zoom (Windows runtime validation pending)
- [x] Bounded local read-only DOCX / XLSX preview using Rust ZIP/OOXML parsing (30 MiB source, 256 ZIP entries, 8 MiB/XML, 100k DOCX chars, 50×20 XLSX cells; 23 focused Rust tests; Windows runtime acceptance pending)
- [ ] OFD and 7z compatibility evaluation on Windows
- [x] Verified project backup / restore including SQLite database, SQL run history, evidence files, historical snapshots, and attachments
- [ ] Complete remaining core modules, then freeze feature scope
- [ ] Integrated Windows regression suite, malformed-file tests, and large-project tests
- [x] Add the missing Windows ICO bundle asset; remaining CI / build blockers still require a real Windows runner
- [ ] Build Windows installer(s), verify artifacts, and test clean install / upgrade / launch
- [ ] Windows release candidate and stable release

## Later platform phase — UOS
- [ ] Evaluate UOS toolchain and dependencies after Windows stability
- [ ] UOS build and compatibility validation

## Build and test cadence
- During feature development, prioritize implementation and focused module-level checks; do not package installers for every incremental change.
- Run full Windows packaging, integrated regression, installation, upgrade, and launch validation after all planned core modules are implemented and feature scope is frozen.
- The workflow runs frontend/Rust verification on windows-latest first, then a dependent Windows installer job. Keeping verification on the target platform avoids making Windows packaging depend on an unavailable Ubuntu runner pool and makes the primary acceptance path Windows-specific. It runs for pull requests targeting develop, can be started manually, and also runs for release tags. Installer artifacts are produced only after compile and test stages pass.

## Current validation note
- Latest verified GitHub Actions run: 49993628339 for commit dc2c8d6271fdddbaddf532104833aa4ef28a2ecc (2026-12-17).
- The `Frontend and Rust verification` job passed all steps: frontend dependency installation, TypeScript/Vite production build, Rust Clippy, `cargo check`, and the complete Rust test suite.
- The dependent `Build Windows installers` job also passed and uploaded artifact `audit-project-manager-windows-b0aa8e4804d3ec0b53c4d41da1e8eadf5d68015e`, containing NSIS x64 and MSI x64 zh-CN installers for version 0.1.0.
- These results establish successful CI compilation, automated tests, and installer packaging. They do not establish clean-install, upgrade, launch, PDF preview, or other runtime acceptance on a physical Windows 10 device; those checks remain outstanding.
- The earlier runner allocation failure and earlier Rust test failures are superseded by this successful run. Do not use those older failures as the current validation status.


## Project backup / restore
- Backups are created outside the active project directory and contain the SQLite database, project files, immutable history snapshots, SQL run artifacts, and attachments.
- A full WAL checkpoint is requested before copying the project database.
- Each file is listed with a relative path, byte size, and SHA-256 digest in a versioned manifest.
- Restore verifies the manifest, rejects path traversal, symlinks, missing/extra/tampered files, checks SQLite integrity, and creates a new project directory without overwriting an existing project.
- The backup manifest is a corruption/integrity check, not a digital signature; it does not prove who created the backup.


## Audit task planning milestone
- Tasks support unique case-insensitive codes, category, owner, priority, planned start/end dates, work description, and review conclusion.
- Status changes are recorded in a dedicated event table with old/new status and operator note; completion is blocked until a conclusion is recorded.
- Tasks can link to project evidence files, and can also participate in the unified six-plus-one entity relationship graph.
- Dashboard statistics (overdue, due-soon, unassigned, and missing-evidence indicators), recent activity, cross-module search, Markdown summary, CSV task register, and evidence register include task records.
- Migrations v4/v5 are forward-only and initialized on demand; they first ensure prior deliverable/evidence-link migrations are applied, then install SQLite triggers that reject updates/deletes to task event history.
- Tests cover create/update/history, append-only history guards, completion guard, field validation, case-insensitive unique codes, evidence linking, v3-to-v5 migration, deadline metrics, CSV formula neutralization, evidence-register export, and backup/restore preservation (pending execution in CI).


## PDF preview implementation
- A Tauri command reads only PDF files inside the selected project root; absolute paths, traversal, symlinks, non-PDF extensions, empty files, and files over 50 MB are rejected.
- PDF bytes are returned to the frontend for local PDF.js rendering; no upload, remote viewer, or external service is used.
- The modal supports page navigation and zoom, disables annotations, and closes on project switch. Password-protected PDFs are reported as unsupported.
- Unit tests cover valid project-relative PDF reads, traversal/absolute paths, invalid file content, empty files, and the size limit. Actual Windows CI and Windows 10 preview verification remain pending.


## Parallel development checkpoint — 2026-12-17

- The Windows verification job and a dedicated Ubuntu 22.04 security-regression job now run in parallel. The Windows installer job is gated on both jobs.
- The Linux lane exercises Unix-only symlink/path tests that Windows cannot execute. It also provisions Tauri's Linux system dependencies and generates the required PNG build icon from the Windows ICO master.
- GitHub Actions run 49999458958 completed the frontend build, Rust Clippy, `cargo check`, complete Rust tests, and the Linux path/symlink regression suite successfully. At the time of this checkpoint, the dependent Windows installer build was still running; no installer success is claimed yet.
- Three stacked workstreams are under active review: Windows CI/dependency reproducibility, backup/migration regression hardening, and SQL version/run-history archive export. Their PRs remain unmerged until their own Windows and Linux verification jobs complete.
- A green CI result is not Windows 10 device acceptance. Clean installation, upgrade, first launch, project lifecycle, SQL archive, and PDF preview still require target-device validation.

- Follow-up: GitHub Actions run 49999458958 subsequently completed successfully across all three jobs, including Windows NSIS/MSI packaging. Artifact `audit-project-manager-windows-0d20af0dbac40826c87912f1eaac430873d42504` was uploaded (7,860,534 bytes; artifact ID 17092120576). This verifies CI packaging, not physical Windows 10 installation or launch.

## SQL archive hardening checkpoint — 2026-12-18

- Integrated the SQL archive/export implementation onto the current SQLite foundation: script metadata, immutable versions, externally recorded runs, append-only amendments, and result attachments are exported as one ZIP bundle with a traceable JSON manifest.
- Archive creation validates stored version SHA-256 values and attachment size/hash before publishing. Output is written to a temporary file and atomically published without replacing an existing destination.
- Path checks reject unsafe object IDs, traversal and absolute paths, Windows drive/separator forms, symlinked metadata/database/attachment parents, and archive destinations inside the project.
- Added 55 isolated path-validation tests: 20 invalid object IDs, 15 invalid attachment filenames, 15 invalid artifact paths, and 5 valid boundary cases.
- SQL remains non-executing: the app stores SQL text and records results supplied from external execution only.
- PR #22 was merged after its own Windows frontend build, Clippy, `cargo check`, full Rust test suite, and Unix path/symlink regression job all passed. The Windows installer job was skipped for this PR validation event; no installer build or Windows 10 device acceptance is claimed.


## Windows catch-up checkpoint — 2026-12-18

- PR #34 was merged into `feat/sqlite-project-foundation` as squash commit `72ccc33`. It brings UOS-originated appearance controls, bounded DOCX/XLSX preview, project file map, integrity report export, and search-result deep links into the Tauri 2 Windows foundation without downgrading Tauri.
- PR #34's Windows frontend/Rust verification and Ubuntu Unix path/symlink regression lanes passed in run `50294917674`. The installer job was skipped by the workflow's PR condition; no installer build or Windows 10 runtime acceptance is claimed for this merge.
- PR #37 adds read-only SQL script version comparison with bounded LCS allocation (500,000 cells) and a 2,000-line render cap. Its first Windows build caught invalid template-literal escaping; the issue was fixed and a fresh run is in progress.
- PR #38 adds clickable Markdown wiki links, daily-log backlinks, exact case-insensitive title resolution, local asset preview routing, and excludes code examples from backlink indexing. The initial Windows build, Clippy, cargo check, and Unix tests passed; latest code-fence correction is in a fresh CI run.\n- PR #39 adds inclusive date-range filters across all seven search categories, applies filtering in SQLite before the 100-result cap, validates real calendar dates and range order, and adds Rust regression tests; Windows/Rust CI is running.
- The old PRs #35/#36 were based on the integration branch and should not be used as merge targets; clean Windows-base PRs are #37/#38.
- CI green is not physical Windows 10 acceptance. Clean install, upgrade, first launch, project lifecycle, PDF/DOCX/XLSX preview, appearance scaling, and full backup/restore remain device-level release gates.

- PR #37 merged into `feat/sqlite-project-foundation` as `2af81ea`. Its current head passed Windows TypeScript/Vite, Clippy, cargo check, the full Rust test suite, and Ubuntu Unix path/symlink regression tests. The installer job was skipped under the normal PR workflow condition; no Windows 10 device acceptance is claimed.

- PR #38 merged into `feat/sqlite-project-foundation` as `ac7a54f`. Its latest-head run passed Windows TypeScript/Vite, Clippy, cargo check, full Rust tests, and Unix path/symlink tests.
- PR #39 merged into `feat/sqlite-project-foundation` as `59d7b43`. Its pre-integration latest-code run passed Windows TypeScript/Vite, Clippy, cargo check, full Rust tests, and Unix path/symlink tests; the post-PR38 combined revalidation run #576 subsequently passed all Windows frontend/Rust and Unix security checks.
- Windows installer jobs were skipped in these PR validations by workflow design. The merges establish CI code quality, not Windows 10 physical-device acceptance or release packaging.

- PR #41 merged into `feat/sqlite-project-foundation` as `844de04`. Windows frontend build, Clippy, cargo check, full Rust tests, and Unix path/symlink regressions passed; installer packaging was skipped.\n- PR #33 is an older duplicate and was closed after PR #41 superseded it.\n- PR #40 merged into `feat/sqlite-project-foundation` as `99dae32`. The Windows frontend build, Clippy, cargo check, full Rust test suite, and Unix path/symlink regression suite all passed in run `50310473352`. The normal PR workflow skipped installer packaging; Windows 10 DOCX/XLSX runtime acceptance remains outstanding.
- The older Office preview PRs #31 and #32 were closed as superseded. The current foundation now has one structured Rust ZIP/OOXML preview path; the former raw-byte frontend parser and duplicate Rust module were removed.


## Windows completion planning checkpoint — 2026-12-18
- Added [docs/WINDOWS_COMPLETION_PLAN.md](WINDOWS_COMPLETION_PLAN.md), defining P0 integration/CI work, remaining core feature gaps, integrated regression, Windows 10 release acceptance, parallel workstreams, and mandatory completion criteria.
- PR #41 is merged. Its Unix symlink/path regression and Windows frontend/Rust verification jobs passed; the Windows installer job was skipped on the PR event.
- PR #9 remains open but is based on an older, diverged foundation (11 commits ahead / 28 behind). Review and transplant useful CI changes onto the current foundation; do not merge the stale branch wholesale.
- PR #1 remains the long-lived feature integration PR against `develop`; the feature foundation is 391 commits ahead / 46 behind and requires deliberate reconciliation before final integration.
- Remaining explicit feature gaps include a generalized forward-only migration runner, format metadata extraction, stronger import fault-injection/concurrency coverage, content-addressed snapshot policy, advanced multi-field search, dedicated progress/trend reporting, and OFD/7z compatibility evaluation. Windows 10 install/upgrade/launch and full workflow acceptance remain release gates.
