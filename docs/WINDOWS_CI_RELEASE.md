# Windows CI and release verification

## Verification pipeline

The Windows workflow is intentionally ordered so packaging cannot run before source verification:

1. Install frontend dependencies and verify direct dependency declarations use exact semantic versions.
2. Run the TypeScript/Vite production build.
3. Run Clippy, `cargo check`, and the complete Rust test suite.
4. Build Windows NSIS/MSI packages only after the verification job succeeds.
5. Run `scripts/verify-windows-artifacts.ps1` to validate installer headers, non-empty outputs, package metadata, and SHA-256 values.
6. Capture the generated npm/Cargo lockfiles for this run.
7. Upload the installers and machine-readable `windows-artifact-manifest.json` together.

The manifest records the application version, commit/ref, UTC creation time, installer format, relative path, byte size, file/product version resources, and SHA-256 digest. It is an integrity inventory, not a digital signature or proof of publisher identity.

## Dependency reproducibility

Direct npm dependencies are pinned to exact versions and the workflow rejects range prefixes. This is not equivalent to a committed `package-lock.json`: transitive dependency resolution is not yet fully reproducible. Until the lockfile is generated with the project toolchain and reviewed, CI continues using `npm install`; do not switch to `npm ci` without committing and validating the lockfile.

Each verification run captures the generated `package-lock.json` and `src-tauri/Cargo.lock` as a short-lived Actions artifact, including SHA-256 and toolchain metadata. This records the exact dependency resolution used by that run and supports failure reproduction, but it is not a substitute for committing reviewed lockfiles. Do not describe subsequent builds as fully locked until the lockfiles are committed and CI uses them.

## Failure interpretation

- A missing runner or queued job is blocked, not failed and not passed.
- A frontend build failure is separate from Rust compilation.
- Clippy, `cargo check`, and `cargo test` are separate gates and must each complete.
- An installer job skipped because verification failed is not a packaging failure.
- A successful Windows runner does not replace installation, upgrade, launch, and business-flow testing on the supported Windows 10 device.

## Local artifact verification

Run from the repository root after `npm run tauri -- build`:

```powershell
pwsh -File scripts/verify-windows-artifacts.ps1
```

The script fails closed if no installers exist, an installer is empty, or the executable/compound-file header is invalid. It writes the manifest atomically and removes its temporary file on failure.
