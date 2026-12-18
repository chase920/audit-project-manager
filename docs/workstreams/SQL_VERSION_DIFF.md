# SQL script version comparison

## User workflow
- Open a script's immutable version history.
- Compare any historical version with the current saved version.
- Review line-level additions and removals without changing either version.

## Safety and performance
- Comparison runs locally; SQL is never executed and no database connection is created.
- Line endings are normalized for comparison only; stored text and hashes remain unchanged.
- LCS allocation is capped at 500,000 cells and rendered output at 2,000 lines.
- Large scripts use a common-prefix/common-suffix summary instead of unbounded allocation.

## Known limitations
- Line-based comparison, not dialect-aware SQL semantic diff.
- No merge, overwrite, or restore action is provided.

## Validation
- Windows TypeScript/Vite and Rust CI.
- Manual checks for equal, inserted, deleted, line-ending and large-script cases.

## SQL syntax preview
- The SQL workspace also provides a local syntax-highlighted read-only preview for the current saved script and while editing.
- Recognizes common SQL keywords, functions, strings, comments, numbers, and operators; source content is rendered as text, never HTML.
- This is presentation highlighting, not dialect parsing or execution; structural validation remains separate.
