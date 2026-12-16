# Audit Project Manager — Product Specification

## Product vision
A local-first audit project workspace combining document management, SQL knowledge management, daily inspection logs, anomaly tracking, deliverable management, and traceable evidence relationships.

## Product principles
1. Local-first: audit source files remain on the user's device by default.
2. Files remain open: source documents and Markdown/SQL files remain accessible outside the application.
3. Relationships are first-class: notes, scripts, evidence, anomalies, and deliverables link bidirectionally.
4. Traceability: preserve recoverable versions for important assets.
5. Lightweight runtime: Rust + Tauri; avoid unnecessary services.
6. Windows-first delivery: prioritize Windows 10 development, testing, packaging, and usability. Consider UOS only after the Windows edition is stable.
7. Safe by default: never commit real audit materials, customer data, project databases, credentials, or production connection details.

## Initial modules
- Project workspace and templates
- Reference materials: Public / Specialized categories
- SQL script library: store scripts, organize by project/business/topic/dialect, annotate purpose and usage, add comments, and perform local syntax/lint checks where practical. SQL is reference material only; the application must not connect to databases, submit queries, execute scripts, or store production connection credentials.
- Browser-based audit workflow: users perform actual SQL queries in their existing browser-based business/audit platforms. The desktop app may help organize and annotate the SQL text, but does not automate or replace those web workflows.
- Daily inspection logs with Markdown and backlinks
- Anomaly register with categories, status, evidence, and versions
- Project file map and full-text search
- Deliverables with tags and anomaly/evidence links
- Embedded Markdown editor and document preview

## MVP acceptance criteria
- Windows 10 app launches reliably and supports light/dark/graphite themes.
- Users can create, open, and switch local projects.
- Project metadata is stored in SQLite; source files remain in ordinary folders.
- Import recognizes file signatures independently of extensions.
- Public/Specialized material classification works.
- Markdown notes and SQL files link to project assets.
- SQL library supports storage, comments/annotations, and optional static syntax validation only; no database execution or browser automation.
- Tests cover migrations, path safety, and relationship integrity.
- CI produces a Windows installer; UOS compatibility is a later, separately validated phase.
