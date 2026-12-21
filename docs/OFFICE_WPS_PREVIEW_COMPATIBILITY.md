# Office / WPS Preview Compatibility Patch

Issue: [#107](https://github.com/chase920/audit-project-manager/issues/107)

## Product objective

Provide safe, local, read-only previews for common Microsoft Office and WPS documents, with WPS compatibility treated as a first-class requirement rather than an extension-name alias.

## Format matrix

| Family | Modern formats | Legacy / alternate formats |
|---|---|---|
| Word | DOCX, DOCM, DOTX, DOTM | DOC, WPS, WPT |
| Excel | XLSX, XLSM, XLTX, XLTM, XLSB | XLS, ET, ETT |
| PowerPoint | PPTX, PPTM, PPSX, PPSM, POTX, POTM | PPT, PPS, DPS, DPT |

The matrix is a target detection/preview scope, not a claim that every format already renders.

## Preview pipeline

1. Inspect file extension and container signature; never trust the extension alone.
2. For OOXML, parse supported package parts in a read-only sandbox. Do not run macros, formulas, external links, OLE objects, scripts, or embedded executables.
3. For legacy binary Office and WPS-native formats, detect supported locally installed conversion engines. Prefer an explicit adapter contract so Microsoft Office / WPS / LibreOffice adapters can be versioned and tested independently.
4. Convert to a restricted preview representation (PDF pages, raster thumbnails, or bounded structured text). Keep conversion output in a per-project temporary/cache directory keyed by source SHA-256 and converter version.
5. If no suitable engine exists, show a precise unsupported-engine message and offer a user-confirmed external-open action. Never silently launch an application.
6. Preserve original bytes, asset versions, and SHA-256. Preview failures must not affect the source asset.

## Security limits

- No network access, macro execution, formula recalculation, external data refresh, or embedded object execution.
- Enforce file-size, decompressed-size, compression-ratio, page/sheet/slide, memory, CPU, and timeout limits.
- Reject path traversal, symlinks, malformed containers, encrypted/protected content when unsupported, and signature/extension mismatches.
- Clean temporary artifacts on success, failure, cancellation, and application exit.
- Render untrusted text as text; do not inject document HTML into the application DOM.

## Implemented in the current integration branch

- Asset import recognizes legacy OLE Office signatures for DOC/XLS/PPT and WPS/WPT/ET/DPS families, plus modern OOXML and macro-enabled ZIP containers.
- Extension/signature mismatch is rejected. Original file bytes remain unchanged.
- Added a bounded, local-only OOXML parser and read-only preview dialog for DOCX/DOTX/DOCM/DOTM, XLSX/XLTX/XLSM/XLTM/XLSB, and PPTX/PPSX/POTX/PPTM/PPSM/POTM.
- WPS/WPT ZIP packages are previewed when they contain the standard WordprocessingML part; ET/ETT ZIP packages when they contain the standard SpreadsheetML workbook part; DPS/DPT ZIP packages when they contain standard presentation slide parts.
- Preview limits include a 30 MiB source file cap, bounded ZIP entry count and XML entry size, bounded text/cell/slide output, and project-root/path/symlink checks.
- Preview parses document text and sheet/slide content only. It does not run macros, formulas, external links, OLE objects, scripts, or embedded executables.
- Focused Rust tests cover WPS/ET ZIP payloads, PPTX slide text extraction, legacy OLE fallback, and container-signature validation.

## Remaining before full Office/WPS acceptance

- Legacy binary DOC/XLS/PPT and proprietary OLE WPS/WPT/ET/DPS are recognized at import but are not rendered. The UI returns a clear conversion instruction instead of executing an external converter.
- WPS-native ZIP packages with non-OOXML internal layouts may not render; only OOXML-compatible package parts are parsed.
- Rich layout, styles, images, charts, formulas/cached values, multiple worksheet navigation, slide thumbnails, and page rendering are not implemented; current preview is bounded text/table extraction.
- Add a sandboxed optional converter adapter only after threat-model review, timeouts, cancellation, temporary-file cleanup and installed Microsoft Office/WPS validation.
- Assemble sanitized, legally distributable real-world fixture samples across application versions and verify Chinese text fidelity on Windows 10/11.

The parser's support is therefore **read-only content extraction for compatible OOXML packages**, not a pixel-perfect Office renderer. No format is considered fully accepted until real fixtures are checked on Windows 10/11 and WPS Office.

## Acceptance gate

No format is marked preview-supported until its fixture is rendered and checked for content correctness, Chinese text fidelity, safe handling of macros/external links, corrupted/encrypted/oversized files, cleanup, and Windows 10/11 behavior. WPS acceptance requires tests with actual WPS Office installations and native WPS samples; LibreOffice-only conversion is insufficient.
