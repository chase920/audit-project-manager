# Windows regression test findings

## 2026-12-17 — project catalog test portability

Windows Actions run `50012368726` executed 180 Rust tests: 178 passed and two failed. Clippy and cargo check passed; Unix security tests also passed.

1. `csv_export_quotes_commas_and_quotes` attempted to create a filename containing a double quote. Windows rejects that character in file names (Win32 invalid filename error 123). The integration test now uses a Windows-valid comma-containing filename to verify CSV quoting; the pure `csv_field_doubles_embedded_quotes` unit test remains responsible for embedded quote escaping.
2. `deterministic_sorting_handles_mixed_case_paths` attempted to create both `A.txt` and `a.txt`. On the default Windows filesystem these names alias, so one file overwrote the other. The case-sensitive tie-breaker test is now Unix-only, while a separate mixed-case ordering test uses distinct names and runs on all platforms.

These are test-fixture portability corrections, not production behavior relaxations. Re-run the complete Windows suite and retain the Unix symlink suite.
