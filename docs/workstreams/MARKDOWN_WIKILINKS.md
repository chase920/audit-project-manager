# Markdown wiki links and backlinks

## User workflow
- Write references using `[[document title]]` in a daily inspection log.
- Click a wiki link in the Markdown preview to open a matching daily log or local project asset.
- Daily-log list shows the number of incoming references from other logs.
- Missing targets display a clear notice; source Markdown is never rewritten.

## Matching rules
- Trim surrounding whitespace and compare titles case-insensitively.
- Daily-log titles take precedence over project asset names; duplicate daily-log titles resolve to the first loaded match, and backlink counts follow the same rule.
- Project assets match by full filename or filename without its final extension.
- Backlink counts are derived from the current project's loaded daily logs; wiki-link text inside fenced or inline code is ignored. No database schema change is needed.

## Known limitations
- Links target daily logs and imported project assets; there is no general Markdown page registry yet.
- Matching is exact after trimming/case folding, not fuzzy search.
- Duplicate asset names resolve to the first matching imported item; a future disambiguation picker may be added.

## Validation
- Windows TypeScript/Vite build.
- Manual checks for links in paragraphs, headings, lists, blockquotes, missing names, case differences, and backlink counts.
