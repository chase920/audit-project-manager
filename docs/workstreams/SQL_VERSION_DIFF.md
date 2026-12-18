# SQL script version comparison

## User workflow
- Open a script's immutable version history.
- Choose any historical version and compare it with the current saved version.
- Review line-level additions and removals without changing either version.
- Close the comparison and continue using the existing history/edit workflow.

## Safety and performance
- Comparison is performed locally in the frontend; no SQL is executed and no database connection is created.
- Line endings are normalized for comparison only; stored SQL text and SHA-256 values are not modified.
- The LCS matrix is capped at 500,000 cells. Larger scripts use a bounded common-prefix/common-suffix summary rather than allocating unbounded memory.
- Rendered diff output is capped at 2,000 lines to avoid freezing the desktop UI.
- Added and removed lines are visually distinguished; unchanged lines remain visible for context.

## Known limitations
- This is a line-based comparison, not an AST or dialect-aware SQL semantic diff.
- Large scripts that exceed the matrix limit show a summarized middle section.
- There is no merge, overwrite, or restore action in the comparison dialog; historical versions remain immutable.

## Validation plan
- TypeScript/Vite build and Windows Rust verification in GitHub Actions.
- Manual Windows 10 checks for equal versions, insertion, deletion, line-ending differences, large scripts, and long lines.
- Verify comparison is read-only and that script/version hashes remain unchanged.
