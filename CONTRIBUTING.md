# Contributing

Thank you for helping improve Audit Project Manager.

## Development priorities

- Windows 10 is the primary target for the current development phase.
- Keep project data local. Do not add telemetry, cloud upload, or remote document processing without an explicit product decision.
- SQL scripts are managed as text only. The application must not execute user SQL, connect to external databases, or store database credentials.
- Preserve evidence provenance and immutable version/history guarantees.
- Validate all file paths against the selected project root. Reject traversal and unsafe symlink handling.
- Treat imported documents and exported CSV files as untrusted input/output; include malformed-file and formula-injection tests where relevant.

## Before opening a pull request

Run the same core checks used by CI from the repository root:

```sh
npm ci
npm run build
cd src-tauri
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo check
cargo test
```

If a command differs from the current workflow, follow the workflow definition under `.github/workflows/` and update this guide in the same change.

## Pull request expectations

- Keep each change focused and explain the user-visible behavior or bug being fixed.
- Add or update automated tests for behavior changes and regressions.
- Include migration and backward-compatibility coverage when changing the SQLite schema.
- Document platform-specific limitations and distinguish CI success from real-device acceptance.
- Never silence a failing test or weaken a safety check merely to make CI pass.
- Do not commit secrets, credentials, real audit evidence, or personal data.

## Reporting issues

Include reproduction steps, expected and actual behavior, application version, operating system version, and relevant sanitized logs. Remove confidential audit data before sharing diagnostic material.
