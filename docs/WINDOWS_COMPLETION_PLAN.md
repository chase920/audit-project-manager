# Windows completion plan and release gates

**Baseline:** `feat/sqlite-project-foundation`  
**Priority:** Windows 10 first. UOS work is deferred until Windows reaches a stable, accepted release.  
**Scope rule:** "All features" means every required item in `docs/PRODUCT_SPEC.md`, every still-open core item in `docs/ROADMAP.md`, and the Windows release acceptance matrix below. A green compile alone is not completion.

## 1. Verified baseline at 2026-12-18

- The current development branch contains the project lifecycle, SQLite-backed project store, evidence import/versioning, daily logs, SQL script/version/run/artifact management, SQL archive export, anomalies, deliverables, audit tasks, typed evidence relationships, project dashboard, unified search, integrity reporting, file map, Markdown wiki links/backlinks, PDF preview, and bounded DOCX/XLSX preview.
- UOS-originated appearance controls, file map, integrity-report export, search deep links, and Office preview have been ported to the Tauri 2 Windows foundation.
- PR #37, #38, #39 and #40 have been integrated after their applicable Windows frontend/Rust and Unix path/security CI checks passed.
- PR #41 has been merged as `844de04510b9f0c55128f57a66843b668fd85b6d`. It rejects symlinked/special project roots and adds regression coverage for root aliases and database-transaction rollback cleanup. Its Windows frontend build, Clippy, cargo check, full Rust tests, and Unix path/symlink tests passed. The Windows installer job was skipped by the PR workflow.
- The foundation is still a feature branch. PR #1 remains open against `develop`; its head is 391 commits ahead and 46 behind at this checkpoint, so final integration/reconciliation with `develop` remains a release-blocking task.
- PR #9 (CI reliability) is not ready to merge directly: it is based on an older foundation and has diverged (11 commits ahead / 28 behind). Its useful changes must be reviewed and transplanted selectively onto the current branch.
- No Windows 10 physical-device acceptance is established by the CI results above.

## 2. Remaining implementation work

### P0 — Make the delivery path trustworthy
- [ ] Reconcile PR #1 / the feature foundation with the current `develop` branch; resolve conflicts by preserving the current Tauri 2 implementation and all merged feature work.
- [ ] Transplant and validate the useful PR #9 CI improvements on the current base: exact direct dependency pins, reproducible lockfile handling, artifact verification, workflow concurrency/timeouts, and Dependabot. Do not merge the stale branch wholesale.
- [ ] Commit reviewed npm and Cargo lockfiles as the reproducible source of truth; use locked installation/build/test commands in CI.
- [ ] Correct roadmap/status documentation so every checkbox reflects code and test evidence, not intention.

### P1 — Finish core functional gaps
- [ ] Add a general forward-only SQLite migration runner, explicit schema version policy, and upgrade tests from every supported legacy schema (including v3/v4/v5 fixtures).
- [ ] Complete asset metadata extraction for supported file types; keep original bytes unchanged and treat extension/signature checks as format consistency, not malware scanning.
- [ ] Add a content-addressed snapshot service or document and test the current immutable snapshot identity/deduplication policy. Never overwrite historical versions.
- [ ] Expand import/path/rollback testing: filesystem fault injection at every publish/rename stage, duplicate-name collisions, concurrent imports, attachment path validation, and cleanup after partial failures.
- [ ] Finish search usability beyond the current seven-category and inclusive date-range filters: multi-field combinations, deterministic sorting, no-result/invalid-range behavior, and practical large-project performance.
- [ ] Implement the dedicated project progress summary and trend report, with clearly defined metrics and CSV/Markdown export where appropriate.
- [ ] Evaluate OFD and 7z support on Windows with real, redistributable test fixtures. Record supported/rejected variants and safe resource limits; do not advertise unsupported formats.
- [ ] Complete Markdown coverage across all intended note types and verify backlinks, broken links, duplicate titles, code fences, and project switching.
- [ ] Verify the Office preview's supported subset and failure messages for encrypted, malformed, macro-enabled, oversized, relationship-traversal, and unsupported workbook/document features.

### P2 — Integrated regression and resilience
- [ ] Build a synthetic fixture corpus only (no real audit/customer data): normal, empty, Unicode, long-path, duplicate-name, read-only, locked/in-use, malformed, truncated, extension-mismatch, symlink, traversal, oversized, ZIP-bomb-like, and corrupted files.
- [ ] Run end-to-end workflows: create/open/switch/close/reopen project; import/update/restore evidence; SQL edit/version/diff/run record/result attachment/archive export; log/anomaly/task/deliverable creation and cross-linking; search/deep-link; backup/restore; integrity scan/report.
- [ ] Verify SQL archive round-trip and manifest SHA-256 for every selected script version, run record, amendment, and original result attachment. SQL must remain storage-only: no DB connections, SQL execution, credential storage, or browser automation.
- [ ] Stress large projects and large files; measure startup, search, file map rendering, backup/restore, and preview memory/time. Establish budgets and fail tests on regressions.
- [ ] Verify all migrations preserve data, foreign keys, append-only histories, and backup compatibility.
- [ ] Run Windows and Unix security suites; no unresolved Clippy warnings, frontend type errors, failing tests, or flaky tests.

### P3 — Windows 10 release acceptance
- [ ] Build NSIS x64 and MSI x64 from the exact tested commit; verify installer headers, metadata, sizes, SHA-256, and artifact manifest.
- [ ] Clean-install on a Windows 10 machine/VM; verify launch, first-run experience, project creation, and app shutdown (no orphan background process).
- [ ] Upgrade from the last distributed version with existing projects; verify project registry, SQLite data, attachments, historical versions, SQL records, and settings survive.
- [ ] Exercise every core workflow on Windows 10, including PDF and DOCX/XLSX previews, theme/display scaling, file map, search deep links, backup/restore, and integrity report export.
- [ ] Test offline operation, paths with spaces/Chinese characters/long names, non-admin account, read-only files, insufficient disk space, and interrupted operations.
- [ ] Publish only after all P0-P3 gates pass; attach checksums, test report, known limitations, and rollback/upgrade notes.

## 3. Parallel workstreams and controls

1. **Integration/CI lane:** PR #1 reconciliation and PR #9 CI transplant. This lane owns the canonical branch and reproducible build.
2. **Data safety lane:** migrations, evidence import/rollback, snapshots, backup/restore, and integrity. No destructive schema or file changes without migration/rollback tests.
3. **User workflow lane:** progress/trend reporting, search enhancements, Markdown relationships, file map, and cross-module navigation.
4. **Format compatibility lane:** PDF/Office/OFD/7z preview and malformed-file/resource-limit tests.
5. **Release acceptance lane:** synthetic end-to-end fixtures, Windows 10 installation/upgrade/launch, process shutdown, performance, and release artifacts.

Each workstream must use a branch based on the latest canonical foundation, make a bounded change, add focused regression tests, and open a PR. Merge only after reviewing the diff and checking the exact PR-head CI run. Avoid stacked PRs based on stale integration branches. Keep a workstream ledger with owner, base/head SHA, scope, tests, CI run, merge SHA, and remaining risks.

## 4. Mandatory completion definition

A feature is complete only when:
- the UI and backend path are both connected;
- validation and error handling are implemented;
- tests cover normal, boundary, and failure paths;
- Windows frontend build, Clippy, cargo check, and full Rust tests pass on the exact PR head;
- Unix-only path/symlink tests pass where relevant;
- documentation and roadmap status are updated.

The product is release-ready only when all required feature checkboxes and all Windows 10 release gates above are complete. CI success is necessary but is not a substitute for physical Windows 10 installation, upgrade, launch, and workflow acceptance.

## 5. User's non-negotiable product boundaries

- Windows 10 is the priority; defer UOS work until Windows is stable.
- Keep the app lightweight, local-first, and usable without a network connection.
- Preserve original evidence files and immutable historical versions.
- SQL is a managed text/script and externally supplied result record only. Never add database connections, query execution, production credentials, or browser automation.
- Use synthetic test data only; never upload real audit evidence or customer data to the repository.
- Do not declare a round complete while a required feature or test is merely queued, skipped, or unverified.
