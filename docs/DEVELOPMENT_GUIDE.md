# Developer onboarding guide

## 1. Product and safety boundaries

Audit Project Manager is a local-first desktop workspace for organizing audit-project evidence and its relationships. Windows 10 is the first target platform. Keep project data local by default and use synthetic fixtures only in development and tests.

**SQL is storage-only.** The application may store, classify, annotate, version, compare, export SQL scripts, and record externally supplied run results. It must never connect to a database, execute SQL, save database credentials, or automate a browser/database client.

Never commit real audit evidence, customer data, project databases, credentials, production connection strings, or personal data.

## 2. Technology map

- Rust + Tauri 2: desktop shell, filesystem boundary, commands, business logic.
- React + TypeScript + Vite: UI and client-side workflows.
- SQLite: local project metadata, relationships, history, and FTS-backed search.
- CodeMirror 6: SQL and Markdown editing/preview.
- PDF.js: bounded, local PDF preview.
- Rust ZIP/OOXML parsing: bounded DOCX/XLSX preview.
- GitHub Actions: Windows frontend/Rust verification, Unix path/symlink regression, and Windows installer packaging.

Start with `README.md`, then read:
1. `docs/ARCHITECTURE.md`
2. `docs/PRODUCT_SPEC.md`
3. `docs/ROADMAP.md`
4. `docs/WINDOWS_COMPLETION_PLAN.md`
5. `docs/ENGINEERING_QUALITY.md`
6. `docs/DEVELOPMENT_HISTORY.md`

## 3. Repository workflow

1. Inspect the latest canonical branch head, open PRs, workflow runs, and outstanding checklist items before editing.
2. Select one bounded workstream and create a fresh branch from the latest validated foundation. Avoid stacking changes on stale integration branches.
3. State the invariant and failure behavior before implementation, especially for migrations, filesystem writes, and backup/restore.
4. Add a focused regression test for every confirmed bug. Use synthetic fixtures for normal, empty, Unicode, malformed, truncated, oversized, traversal, symlink, permission, and rollback cases.
5. Review both sides of each Tauri command: Rust implementation/registration and frontend name/argument/return shape.
6. Run relevant local checks; then open a PR and wait for the exact PR-head CI result before merge.
7. After merge, verify the resulting branch head and run status. Record the SHA, changed scope, checks, and remaining risks in the development history.

## 4. Quality gates

Use the repository's pinned toolchain and lockfiles. Typical checks:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D clippy::dbg_macro -D clippy::todo
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npm run build
npm run tauri -- build
```

Do not report a check as passed unless it actually ran and its result is available. A skipped job, runner allocation failure, static review, or successful compile is not equivalent to a passing test suite or device acceptance.

## 5. Data and filesystem invariants

- SQLite migrations are forward-only, ordered, transactional, idempotent, and covered by fixtures for supported legacy versions.
- Reject unsupported future schema versions before any migration writes.
- Preserve original evidence bytes; historical snapshots are immutable.
- Validate canonical project-root containment and every relative path. Reject traversal, symlinked path components, and special files where only regular files are expected.
- Coordinate filesystem publication and database transactions with explicit rollback/cleanup.
- Backups include SQLite data, project files, snapshots, and attachments; verify manifest inventory, sizes, SHA-256, and database integrity before restore.
- Restore into a new, non-existing destination; never silently overwrite a project.
- Treat user-controlled names, labels, notes, filenames, and imported content as untrusted input.

## 6. Platform and release policy

Windows is the priority. A successful Windows CI build establishes that the tested revision compiled, passed the executed automated checks, and produced installer artifacts. It does **not** establish Windows 10 clean install, upgrade, launch, shutdown, or end-to-end workflow acceptance.

Stable release requires all release gates in `docs/WINDOWS_COMPLETION_PLAN.md`, including physical Windows 10 acceptance and artifact checksum verification. Keep release notes explicit about tested commit, installer names, hashes, known limitations, and rollback/upgrade guidance.

## 7. Efficient debugging lessons

- Rust type mismatches often originate in expression-vs-statement boundaries; inspect every branch's return type.
- Resolve ownership/move errors by extracting fields before moving a struct, rather than cloning blindly.
- For SQL UNION queries, align every branch's column count/order/types and explicitly alias outer-visible columns.
- Centralize migration sequencing; do not let UI list/search/report entry points each invent their own upgrade order.
- File writes and SQLite commits are separate transactional systems; design compensating rollback and fault injection.
- Async UI requests need cancellation or request identity so stale responses cannot overwrite the current project/view.
- Spreadsheet exports must neutralize formula injection; Markdown exports must escape user-controlled structure.
- Bounded parsing must cap source size, archive entries, expanded XML size, and rendered output; malformed inputs need deterministic errors.

## 8. Definition of done

A change is complete only when implementation, validation, regression tests, docs, and exact-head CI evidence agree. Record each status separately:
- Implemented/committed
- Reviewed
- Automated checks passed
- Windows 10 device accepted

Never collapse these into a single “done” label.
