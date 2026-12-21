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

## Implemented in this patch slice

- Asset import recognizes legacy OLE Office signatures for DOC/XLS/PPT and WPS/WPT/ET/DPS families.
- Asset import recognizes ZIP-container Office Open XML families, macro-enabled Office containers, slideshow formats, and WPS ZIP-container variants.
- Extension/signature mismatch is rejected with a clear error rather than importing a mislabeled file as a supported office document.
- Added focused Rust tests for legacy OLE, modern ZIP containers, WPS formats, and mismatched signatures.

## Not yet complete

This first vertical slice expands safe format identification and import acceptance. It does **not** claim full rendering yet. Remaining implementation work:

- Build OOXML read-only parsers and preview UI for DOCX/XLSX/PPTX.
- Add converter adapters for old binary Office and WPS proprietary files, including real installed WPS Office and Microsoft Office compatibility testing.
- Add preview metadata, page/sheet/slide navigation, cache invalidation, cancellation and error reporting.
- Assemble legally distributable, sanitized real-world fixture samples across application versions.
- Verify Windows 10/11 offline behavior and converter availability.

## Acceptance gate

No format is marked preview-supported until its fixture is rendered and checked for content correctness, Chinese text fidelity, safe handling of macros/external links, corrupted/encrypted/oversized files, cleanup, and Windows 10/11 behavior. WPS acceptance requires tests with actual WPS Office installations and native WPS samples; LibreOffice-only conversion is insufficient.
