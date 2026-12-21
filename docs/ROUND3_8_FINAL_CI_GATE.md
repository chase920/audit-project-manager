# Round 3–8 CI validation snapshot

Validation mirror for PR #88 at 4a28a461d07b99dc116d581d06039c9ba12865e8.

Changes since the prior CI run:
- Rustfmt correction in backup_store.rs.
- Search index query now selects anomalies.issue_number before mapping all seven selected columns; the existing anomaly indexing tests exercise this path.
- Round 7 immutable template versions and source snapshots remain included.

Required gates: frontend build/regression, Rust fmt/Clippy/check/test, Windows NSIS/MSI package build and artifact hash validation. This PR is a validation mirror only; PR #88 is the integration record and this PR must not be merged independently.
