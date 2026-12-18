# Unified search date filters

## Behavior
- Unified project search accepts optional inclusive start and end dates.
- Dates filter each result by its source record's `updated_at`; SQL run records use their execution timestamp, falling back to creation time.
- Entity-type filtering remains available and combines with the date range.
- The backend validates strict `YYYY-MM-DD` calendar dates, leap days, and start/end ordering before querying SQLite.
- Date filtering is applied in SQLite before the 100-result cap, so the limit applies to the filtered result set rather than a client-side subset.

## Safety
- Date values are bound SQL parameters; user input is never concatenated into SQL.
- Empty bounds mean unbounded on that side.
- The feature is read-only and does not change audit records.

## Validation
- Rust tests cover inclusive bounds, exclusion outside the range, unbounded searches, malformed dates, impossible dates, and reversed ranges.
- Windows TypeScript/Vite, Clippy, cargo check, Rust tests, and Unix security tests run in CI.
