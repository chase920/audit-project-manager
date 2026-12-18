# DOCX / XLSX local preview

## Supported behavior
- Preview only files inside the active project directory, using project-relative paths.
- Reject project-root, metadata-directory, database-file, intermediate-directory, and target-file symlinks.
- Accept DOCX and XLSX extensions case-insensitively; validate the ZIP container and required XML entries.
- DOCX: extract readable paragraph text in document order, including text runs and table-cell paragraphs; decode standard and numeric XML entities.
- XLSX: display the first worksheet, its name, shared strings, inline strings, and cached cell values. Preview is bounded to 50 rows and 20 columns.
- No Office file is modified, uploaded, executed, or opened through an external service.

## Resource limits
- Maximum source file size: 30 MiB.
- Maximum archive entries: 256.
- Maximum individual XML part: 8 MiB.
- DOCX extracted text: 100,000 characters.
- XLSX preview: 50 rows × 20 columns.

## Deliberate limitations
- This is a lightweight content preview, not a full Microsoft Office renderer.
- XLSX formulas are not recalculated; only cached values are shown.
- Cell formatting, merged-cell layout, charts, images, pivot tables, macros, embedded objects, comments, and multiple-sheet navigation are not rendered.
- Password-protected and encrypted Office packages are not supported.
- XML is parsed with bounded local tag/entity extraction; external entities and DTD resolution are never performed.

## Validation
- 23 Rust tests cover DOCX paragraphs/runs/table text, XML entity decoding, XLSX shared/inline strings, workbook relationships, unsafe paths, invalid ZIPs, missing parts, oversized XML, file-size limits, preview bounds, exact text-limit boundary behavior, and symlink rejection.
- Windows and Unix CI must pass before merge; Windows 10 runtime verification remains separate.
