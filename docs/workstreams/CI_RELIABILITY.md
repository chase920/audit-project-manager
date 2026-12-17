# Windows CI reliability workstream

## Goal
Make the Windows 10 delivery path reproducible and diagnostically useful without treating a queued or unallocated runner as a test result.

## Scope
- Audit workflow triggers, job dependencies, permissions, artifact paths, and failure reporting.
- Make frontend dependency installation deterministic; add and commit a package lockfile before switching CI to `npm ci`.
- Preserve the order: frontend build -> Clippy -> cargo check -> cargo test -> Windows installer packaging.
- Verify that NSIS/MSI artifacts exist and are uploaded only after all verification steps pass.
- Record workflow run ID, commit SHA, job conclusions, and artifact names in release notes.

## Acceptance
- A PR-triggered Windows runner executes all verification steps (no skipped or empty job).
- TypeScript/Vite build, Clippy, cargo check, and all Rust tests pass.
- Installer job runs only after verification succeeds and uploads expected x64 installer(s).
- A failed or unavailable runner is reported as blocked, never as passed.
- Document the remaining Windows 10 physical-device checks separately from CI.

## Current observation
At kickoff, run 49996433875 is executing on the PR head. Frontend build has passed; Clippy is in progress. Do not change workflow triggers or claim success until the run completes and its job steps are inspected.

## Out of scope
UOS packaging and physical Windows 10 acceptance are separate later gates.

- A Linux security lane now executes Unix-only symlink/path regression tests; Windows packaging is gated on both Windows and Unix verification.
