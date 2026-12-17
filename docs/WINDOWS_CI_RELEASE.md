# Windows CI and release verification

## Verification pipeline

The Windows workflow is intentionally ordered so packaging cannot run before source verification:

1. Install frontend dependencies and verify direct dependency declarations use exact semantic versions.
2. Run the TypeScript/Vite production build.
3. Run Clippy, `cargo check`, and the complete Rust test suite.
4. Capture the generated npm/Cargo lockfiles and their SHA-256/toolchain manifest.
5. Upload those lockfiles as a short-lived Actions artifact.
6. The Windows packaging job downloads the exact same lockfiles, restores them, and uses `npm ci` plus Cargo's locked resolution.
7. Build NSIS/MSI packages, validate installer headers and metadata, then upload the installers with `windows-artifact-manifest.json`.

The manifest records the application version, commit/ref, UTC creation time, installer format, relative path, byte size, file/product version resources, and SHA-256 digest. It is an integrity inventory, not a digital signature or proof of publisher identity.

## Dependency reproducibility

Direct npm dependencies are pinned to exact versions. The verification job resolves transitive dependencies once, then captures `package-lock.json` and `src-tauri/Cargo.lock` with SHA-256 and toolchain metadata. The Windows packaging job restores that artifact and uses `npm ci` plus `cargo check --locked`. The Unix security job also depends on verification, restores the same `Cargo.lock`, and runs `cargo test --locked`. Thus Windows verification, Unix path/symlink tests, and Windows packaging share one Cargo dependency graph within a run.

The lockfiles are currently generated per run and retained as short-lived Actions artifacts; they are not yet committed. This guarantees within-run consistency and supports reproduction of a specific run, but not identical dependency resolution across future runs. Long-term reproducibility still requires committing reviewed lockfiles and using them as the source of truth.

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
