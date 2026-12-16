# Audit Project Manager — Product Specification

## Product vision
A local-first, cross-platform audit project workspace combining document management, SQL knowledge management, daily inspection logs, anomaly tracking, deliverable management, and traceable evidence relationships.

## Product principles
1. Local-first: audit source files remain on the user's device by default.
2. Files remain open: source documents and Markdown/SQL files remain accessible outside the application.
3. Relationships are first-class: notes, scripts, evidence, anomalies, and deliverables link bidirectionally.
4. Traceability: preserve recoverable versions for important assets.
5. Lightweight runtime: Rust + Tauri; avoid unnecessary services.
6. Cross-platform core: Windows 10 first; validate UOS 20 continuously.
7. Safe by default: never commit real audit materials, customer data, project databases, credentials, or production connection details.

## Initial modules
- Project workspace and templates
- Reference materials: Public / Specialized categories
- SQL library with dialect metadata and version history
- Daily inspection logs with Markdown and backlinks
- Anomaly register with categories, status, evidence, and versions
- Project file map and full-text search
- Deliverables with tags and anomaly/evidence links
- Embedded Markdown editor and document preview

## MVP acceptance criteria
- Windows 10 app launches reliably and supports light/dark themes.
- Users can create, open, and switch local projects.
- Project metadata is stored in SQLite; source files remain in ordinary folders.
- Import recognizes file signatures independently of extensions.
- Public/Specialized material classification works.
- Markdown notes and SQL files link to project assets.
- Tests cover migrations, path safety, and relationship integrity.
- CI produces a Windows installer; UOS compatibility is validated separately.
